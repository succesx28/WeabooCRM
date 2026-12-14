mod support;

use app::models::{Order, Role, Tenant};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::{Value, json};
use support::{checkout_form, member_of, product_in};

/// Fills a new visitor's cart and posts the checkout for `date`, returning the response.
async fn checkout(
    app: &Application,
    tenant: &Tenant,
    variant_id: u64,
    quantity: i32,
    date: &str,
    total: &str,
) -> laravel::testing::TestResponse {
    let session = app
        .post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(json!({ "variant_id": variant_id, "quantity": quantity }))
        .await;
    let mut form: Value = checkout_form(total);
    form["delivery"]["date"] = json!(date);

    app.post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(form)
        .await
}

#[laravel::test]
async fn the_store_rules_decide_dates_room_and_shipping(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let (_, figure) = product_in(&tenant, "Figura Goku", "120", 10).await?;
    let (_, statue) = product_in(&tenant, "Estatua Shenron", "250", 10).await?;
    let rules = json!({
        "min_days_ahead": 2, "max_days_ahead": 9, "closed_weekdays": [7],
        "slot_capacity": 1, "shipping_cost": "10", "free_shipping_from": "200",
    });

    app.put("/panel/api/delivery-settings")
        .acting_as(&seller)
        .json(rules.clone())
        .await
        .assert_forbidden();
    app.put("/panel/api/delivery-settings")
        .acting_as(&admin)
        .json(json!({ "min_days_ahead": 5, "max_days_ahead": 3, "shipping_cost": "0" }))
        .await
        .assert_invalid(&["max_days_ahead"]);
    app.put("/panel/api/delivery-settings")
        .acting_as(&admin)
        .json(json!({
            "min_days_ahead": 1, "max_days_ahead": 3, "shipping_cost": "0",
            "closed_weekdays": [1, 2, 3, 4, 5, 6, 7],
        }))
        .await
        .assert_invalid(&["closed_weekdays"]);
    app.put("/panel/api/delivery-settings")
        .acting_as(&admin)
        .json(rules)
        .await
        .assert_ok()
        .assert_json_path("closed_weekdays", json!([7]))
        .assert_json_path("shipping_cost", "10.00");

    let today = app::http::handlers::crm::leads::today()?;
    let dates: Vec<String> = (2..=9)
        .map(|days: i64| today.saturating_add(days.days()))
        .filter(|date| date.weekday().to_monday_one_offset() != 7)
        .map(|date| date.to_string())
        .collect();
    app.get(format!("/tienda/{}/checkout", tenant.slug))
        .await
        .assert_inertia()
        .equals("delivery_dates", json!(dates))
        .equals("shipping.cost", "10.00")
        .equals("shipping.free_from", "200.00");
    let day = dates[0].clone();

    // Tomorrow is too soon now.
    checkout(
        &app,
        &tenant,
        figure.id,
        1,
        &today.saturating_add(1.days()).to_string(),
        "130",
    )
    .await
    .assert_invalid(&["delivery.date"]);
    // The total the visitor saw must include shipping.
    checkout(&app, &tenant, figure.id, 1, &day, "120")
        .await
        .assert_invalid(&["expected_total"]);
    let placed = checkout(&app, &tenant, figure.id, 1, &day, "130").await;
    placed.assert_created();
    let order = Order::find_or_fail(placed.json()["id"].as_u64().unwrap()).await?;
    assert_eq!(order.shipping_total.to_string(), "10.00");
    assert_eq!(order.grand_total.to_string(), "130.00");

    // The afternoon of that day is now full.
    app.get(format!("/tienda/{}/api/horarios-de-entrega?date={day}", tenant.slug))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("1.value", "afternoon")
        .assert_json_path("1.available", false)
        .assert_json_path("0.available", true);
    checkout(&app, &tenant, statue.id, 1, &day, "250")
        .await
        .assert_invalid(&["delivery.slot"]);

    // Big enough orders ship free.
    let placed = checkout(&app, &tenant, statue.id, 1, &dates[1], "250").await;
    placed.assert_created();
    let order = Order::find_or_fail(placed.json()["id"].as_u64().unwrap()).await?;
    assert_eq!(order.shipping_total.to_string(), "0.00");

    Ok(())
}
