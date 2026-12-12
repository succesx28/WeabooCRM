mod support;

use app::models::Tenant;
use laravel::model::update;
use laravel::testing::prelude::*;
use support::{checkout_form, first_delivery_date, product_in};

/// Places an order in a new store and returns its tracking code.
async fn placed_order(app: &Application) -> laravel::Result<(Tenant, String)> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Figura Goku", "129.90", 5).await?;

    let session = app
        .post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(json!({ "variant_id": variant.id, "quantity": 1 }))
        .await;
    let placed = app
        .post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(checkout_form("129.90"))
        .await;
    let code = placed.json()["tracking_code"].as_str().unwrap().to_owned();

    Ok((tenant, code))
}

#[laravel::test]
async fn the_tracking_page_shows_progress_without_personal_data(app: Application) -> laravel::Result<()> {
    let (tenant, code) = placed_order(&app).await?;

    app.get(format!("/pedido/{code}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("store/Tracking")
        .equals("order.store_name", tenant.name.clone())
        .equals("order.order_number", "P-000001")
        .equals("order.status", "pending_payment")
        .equals("order.payment_status", "pending")
        .equals("order.delivery_status", "pending")
        .equals("order.delivery_date", first_delivery_date())
        .equals("order.delivery_window", "14:00 – 18:00")
        .equals("order.district", "Lince")
        .equals("order.items.0.name", "Figura Goku")
        .equals("order.items.0.quantity", 1)
        .missing("order.contact_email")
        .missing("order.contact_phone")
        .missing("order.billing_document_number")
        .missing("order.billing_name")
        .missing("order.grand_total")
        .missing("order.id")
        .missing("order.tracking_code_hash");

    let page = app.get(format!("/pedido/{code}")).await;
    let body = page.text();
    for private in ["45678912", "rosa@example.com", "987 654 321", "Av. Arequipa", "Quispe"] {
        assert!(!body.contains(private), "the page leaks {private}");
    }

    Ok(())
}

#[laravel::test]
async fn unknown_or_malformed_codes_get_the_same_answer(app: Application) -> laravel::Result<()> {
    let (mut tenant, code) = placed_order(&app).await?;

    for attempt in ["1234567890123456", "12345", "abcdefghijklmnop", "12345678901234567"] {
        app.get(format!("/pedido/{attempt}"))
            .await
            .assert_ok()
            .assert_inertia()
            .component("store/Tracking")
            .equals("searched", true)
            .equals("order", serde_json::Value::Null);
    }

    update!(tenant { is_active: false }).await?;
    app.get(format!("/pedido/{code}"))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("order", serde_json::Value::Null);

    app.get("/pedido")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("searched", false);

    Ok(())
}

#[laravel::test]
async fn guessing_codes_is_rate_limited(app: Application) -> laravel::Result<()> {
    for attempt in 0..20 {
        app.get(format!("/pedido/{:016}", attempt)).await.assert_ok();
    }

    app.get("/pedido/0000000000000099").await.assert_too_many_requests();

    Ok(())
}
