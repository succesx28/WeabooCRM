mod support;

use app::models::{AuditAction, AuditLog, Delivery, DeliveryStatus, Order, OrderStatus, Role, Tenant};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;
use support::{first_delivery_date, member_of, paid_order, place_order, product_in};

async fn ready_order(app: &Application, tenant: &Tenant) -> laravel::Result<(Order, Delivery)> {
    let mut order = paid_order(app, tenant).await?;
    update!(order {
        status: OrderStatus::ReadyForDelivery
    })
    .await?;
    let delivery = Delivery::query()
        .filter(Delivery::order_id.eq(order.id))
        .first()
        .await?
        .unwrap();

    Ok((order, delivery))
}

#[laravel::test]
async fn an_admin_schedules_a_delivery_and_only_its_operator_sees_it(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (order, delivery) = ready_order(&app, &tenant).await?;
    // An unpaid order never shows up on the route.
    let (_, variant) = product_in(&tenant, "Figura Vegeta", "90", 5).await?;
    place_order(&app, &tenant, &variant, 1, "90").await;
    let admin = member_of(&tenant, Role::Admin).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;
    let other_driver = member_of(&tenant, Role::DeliveryOperator).await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    app.get("/panel/api/deliveries")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("data.0.order_number", order.order_number.as_str())
        .assert_json_path("data.0.delivery_status", "pending")
        .assert_json_path("data.0.items.0.quantity", 1);
    app.get("/panel/api/deliveries")
        .acting_as(&driver)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 0);
    app.get("/panel/api/deliveries")
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    let url = format!("/panel/api/deliveries/{}", delivery.id);
    app.put(&url)
        .acting_as(&admin)
        .json(json!({ "assigned_operator_id": seller.id, "delivery_date": first_delivery_date(), "slot": "morning" }))
        .await
        .assert_invalid(&["assigned_operator_id"]);
    app.put(&url)
        .acting_as(&admin)
        .json(json!({ "assigned_operator_id": driver.id, "delivery_date": "2020-01-01", "slot": "morning" }))
        .await
        .assert_invalid(&["delivery_date"]);
    app.put(&url)
        .acting_as(&driver)
        .json(json!({ "assigned_operator_id": driver.id, "delivery_date": first_delivery_date(), "slot": "morning" }))
        .await
        .assert_forbidden();
    app.put(&url)
        .acting_as(&admin)
        .json(json!({ "assigned_operator_id": driver.id, "delivery_date": first_delivery_date(), "slot": "morning" }))
        .await
        .assert_ok()
        .assert_json_path("delivery_status", "scheduled")
        .assert_json_path("delivery_time_start", "09:00")
        .assert_json_path("operator.id", driver.id);

    app.get("/panel/api/deliveries")
        .acting_as(&driver)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 1);
    app.get("/panel/api/deliveries")
        .acting_as(&other_driver)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 0);
    app.post(format!("{url}/updates"))
        .acting_as(&other_driver)
        .json(json!({ "status": "on_the_way" }))
        .await
        .assert_not_found();
    app.get("/panel/api/deliveries?unassigned=true")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 0);

    let scheduled = AuditLog::query()
        .filter(AuditLog::tenant_id.eq(tenant.id) & AuditLog::action.eq(AuditAction::DeliveryScheduled))
        .count()
        .await?;
    assert_eq!(scheduled, 1);

    Ok(())
}

#[laravel::test]
async fn the_operator_takes_the_order_out_and_reports_how_it_went(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (order, mut delivery) = ready_order(&app, &tenant).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;
    update!(delivery {
        assigned_operator_id: Some(driver.id),
        delivery_status: DeliveryStatus::Scheduled,
    })
    .await?;
    let url = format!("/panel/api/deliveries/{}/updates", delivery.id);

    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "delivered" }))
        .await
        .assert_invalid(&["status"]);
    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "on_the_way" }))
        .await
        .assert_ok()
        .assert_json_path("delivery_status", "on_the_way")
        .assert_json_path("order_status", "out_for_delivery");

    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "failed" }))
        .await
        .assert_invalid(&["notes"]);
    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "failed", "notes": "Nadie en casa" }))
        .await
        .assert_ok()
        .assert_json_path("delivery_status", "failed")
        .assert_json_path("delivery_notes", "Nadie en casa")
        .assert_json_path("order_status", "ready_for_delivery");

    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "on_the_way" }))
        .await
        .assert_ok();
    app.post(&url)
        .acting_as(&driver)
        .json(json!({ "status": "delivered" }))
        .await
        .assert_ok()
        .assert_json_path("delivery_status", "delivered")
        .assert_json_path("order_status", "delivered");

    let order = Order::find_or_fail(order.id).await?;
    assert_eq!(order.status, OrderStatus::Delivered);
    let history = app::models::OrderStatusChange::query()
        .filter(app::models::OrderStatusChange::order_id.eq(order.id))
        .filter(app::models::OrderStatusChange::comment.eq("No se pudo entregar: Nadie en casa"))
        .count()
        .await?;
    assert_eq!(history, 1);

    Ok(())
}

#[laravel::test]
async fn deliveries_of_other_stores_are_invisible(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (_, foreign) = ready_order(&app, &other).await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    app.get("/panel/api/deliveries")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 0);
    app.put(format!("/panel/api/deliveries/{}", foreign.id))
        .acting_as(&admin)
        .json(json!({ "assigned_operator_id": null, "delivery_date": first_delivery_date(), "slot": "morning" }))
        .await
        .assert_not_found();
    app.post(format!("/panel/api/deliveries/{}/updates", foreign.id))
        .acting_as(&admin)
        .json(json!({ "status": "on_the_way" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_dashboard_counts_only_the_operators_route_for_today(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, mut mine) = ready_order(&app, &tenant).await?;
    let (_, mut theirs) = ready_order(&app, &tenant).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;
    let other_driver = member_of(&tenant, Role::DeliveryOperator).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let today = app::http::handlers::crm::leads::today()?;
    update!(mine {
        assigned_operator_id: Some(driver.id),
        delivery_status: DeliveryStatus::Scheduled,
        delivery_date: today,
    })
    .await?;
    update!(theirs {
        assigned_operator_id: Some(other_driver.id),
        delivery_status: DeliveryStatus::Scheduled,
        delivery_date: today,
    })
    .await?;

    app.get("/panel/api/dashboard/deliveries")
        .acting_as(&driver)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("1.status", "scheduled")
        .assert_json_path("1.count", 1);
    app.get("/panel/api/dashboard/deliveries")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("1.count", 2);

    Ok(())
}
