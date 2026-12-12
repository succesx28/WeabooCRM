mod support;

use app::models::{InventoryMovement, Order, OrderStatus, PaymentStatus, ProductVariant, Role, Tenant};
use laravel::model::update;
use laravel::testing::prelude::*;
use support::{member_of, place_order, product_in};

async fn order_in(app: &Application, tenant: &Tenant) -> laravel::Result<(Order, ProductVariant)> {
    let (_, variant) = product_in(tenant, "Figura Goku", "129.90", 5).await?;
    let (_, placed) = place_order(app, tenant, &variant, 2, "259.80").await;

    Ok((Order::find_or_fail(placed["id"].as_u64().unwrap()).await?, variant))
}

#[laravel::test]
async fn staff_list_their_store_orders_by_role(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (order, _) = order_in(&app, &tenant).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;

    app.get("/panel/api/orders")
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("data.0.order_number", "P-000001")
        .assert_json_path("data.0.status", "pending_payment")
        .assert_json_path("data.0.district", "Lince");

    app.get(format!("/panel/api/orders/{}", order.id))
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("items.0.quantity", 2)
        .assert_json_path("delivery.address_text", "Av. Arequipa 1234, dpto 502")
        .assert_json_path("history.0.new_status", "pending_payment");

    app.post(format!("/panel/api/orders/{}/status-changes", order.id))
        .acting_as(&seller)
        .json(json!({ "status": "cancelled" }))
        .await
        .assert_forbidden();

    app.get("/panel/api/orders")
        .acting_as(&driver)
        .header("accept", "application/json")
        .await
        .assert_forbidden();
    app.get("/panel/pedidos").acting_as(&driver).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn orders_of_other_stores_are_invisible(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (foreign, _) = order_in(&app, &other).await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    app.get("/panel/api/orders")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 0);
    app.get(format!("/panel/api/orders/{}", foreign.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found();
    app.post(format!("/panel/api/orders/{}/status-changes", foreign.id))
        .acting_as(&admin)
        .json(json!({ "status": "cancelled" }))
        .await
        .assert_not_found();
    app.get(format!("/panel/pedidos/{}", foreign.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn staff_move_paid_orders_forward_one_step_at_a_time(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (mut order, _) = order_in(&app, &tenant).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let url = format!("/panel/api/orders/{}/status-changes", order.id);

    // Nobody marks an order paid by hand.
    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "status": "paid" }))
        .await
        .assert_invalid(&["status"]);
    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "status": "preparing" }))
        .await
        .assert_invalid(&["status"]);

    update!(order {
        status: OrderStatus::Paid,
        payment_status: PaymentStatus::Paid,
    })
    .await?;

    for status in ["preparing", "ready_for_delivery", "out_for_delivery"] {
        app.post(&url)
            .acting_as(&admin)
            .json(json!({ "status": status }))
            .await
            .assert_ok()
            .assert_json_path("status", status);
    }

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "status": "delivered", "comment": "Recibió el portero" }))
        .await
        .assert_ok()
        .assert_json_path("status", "delivered")
        .assert_json_path("delivery.delivery_status", "delivered")
        .assert_json_path("history.0.comment", "Recibió el portero")
        .assert_json_path("history.0.author_name", admin.name.clone())
        .assert_json_path("next_statuses", json!([]));

    // A paid order is never cancelled here: it needs a refund.
    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "status": "cancelled" }))
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test]
async fn cancelling_an_unpaid_order_gives_its_stock_back(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (order, variant) = order_in(&app, &tenant).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 3);

    app.post(format!("/panel/api/orders/{}/status-changes", order.id))
        .acting_as(&admin)
        .json(json!({ "status": "cancelled", "comment": "El cliente desistió" }))
        .await
        .assert_ok()
        .assert_json_path("status", "cancelled")
        .assert_json_path("history.0.comment", "El cliente desistió");

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 5);

    app.get("/panel/api/orders?status=cancelled")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 1);
    app.get("/panel/api/orders?status=paid")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 0);

    Ok(())
}

#[laravel::test]
async fn cancelling_an_order_that_never_reserved_stock_gives_nothing_back(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (order, variant) = order_in(&app, &tenant).await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    // Orders placed before reservations existed have no reservation in the ledger.
    InventoryMovement::query()
        .filter(InventoryMovement::reference_id.eq(order.id))
        .delete()
        .await?;

    for _ in 0..2 {
        app.post(format!("/panel/api/orders/{}/status-changes", order.id))
            .acting_as(&admin)
            .json(json!({ "status": "cancelled" }))
            .await;
    }

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 3);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_counts_orders_by_status(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    order_in(&app, &tenant).await?;
    order_in(&app, &other).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;

    app.get("/panel/api/dashboard/orders")
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_json_path("0.status", "pending_payment")
        .assert_json_path("0.count", 1)
        .assert_json_path("1.count", 0);
    app.get("/panel/api/dashboard/orders")
        .acting_as(&driver)
        .await
        .assert_forbidden();

    Ok(())
}
