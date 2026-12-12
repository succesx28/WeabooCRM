mod support;

use app::mail::{OrderPaid, OrderPlaced};
use app::models::{
    Order, OrderStatus, OrderStatusChange, Payment, PaymentStatus, PaymentWebhookEvent, ProductVariant, Tenant,
    WebhookProcessing, expire_unpaid_orders,
};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use support::{place_order, product_in};

fn app_with_culqi() -> Application {
    app::testing::configure()
        .with_envs([
            ("CULQI_PUBLIC_KEY", "pk_test_tienda"),
            ("CULQI_SECRET_KEY", "sk_test_tienda"),
        ])
        .create()
}

/// Culqi's answer to a successful charge: it echoes the amount and metadata it was sent.
fn successful_charge(request: &Request) -> client::FakeResponse {
    let sent = request.data();
    client::response().status(201).json(json!({
        "object": "charge",
        "id": "chr_test_ok1",
        "amount": sent["amount"],
        "currency_code": "PEN",
        "response_code": "venta_exitosa",
        "state": "Exitosa",
        "metadata": sent["metadata"],
        "source": { "object": "token", "card_number": "411111******1111" },
    }))
}

fn charge_lookup(id: &str, amount: &str, order_id: u64) -> serde_json::Value {
    json!({
        "object": "charge",
        "id": id,
        "amount": amount,
        "currency_code": "PEN",
        "response_code": "venta_exitosa",
        "state": "Exitosa",
        "metadata": { "order_id": order_id.to_string() },
    })
}

fn pay_url(tenant: &Tenant, order: &serde_json::Value) -> String {
    format!("/tienda/{}/api/pedidos/{}/pagos", tenant.slug, order["id"])
}

#[laravel::test(app = app_with_culqi)]
async fn a_successful_charge_marks_the_order_paid(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let http = client::fake().with("api.culqi.com/v2/charges", successful_charge);
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Figura Goku", "129.90", 5).await?;

    let (session, placed) = place_order(&app, &tenant, &variant, 2, "259.80").await;
    assert!(placed["pay_before"].is_string());
    mail.assert_queued::<OrderPlaced>();

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_abc123", "amount": "1.00" }))
        .await
        .assert_ok()
        .assert_json_path("status", "paid");

    // The amount comes from the order on the server, never from the browser.
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.has_header("authorization", "Bearer sk_test_tienda")
            && request.data()["amount"] == "25980"
            && request.data()["source_id"] == "tkn_test_abc123"
            && request.data()["currency_code"] == "PEN"
    });

    let order = Order::query().first().await?.unwrap();
    assert_eq!(order.status, OrderStatus::Paid);
    assert_eq!(order.payment_status, PaymentStatus::Paid);
    assert_eq!(order.reservation_expires_at, None);

    let payment = Payment::query().first().await?.unwrap();
    assert_eq!(payment.status, PaymentStatus::Paid);
    assert_eq!(payment.payment_method, "card");
    assert_eq!(payment.provider_payment_id.as_deref(), Some("chr_test_ok1"));
    let raw = payment.raw_response_json.unwrap();
    assert!(raw.get("source").is_none(), "card details must not be stored");

    let history = OrderStatusChange::query().order_by(OrderStatusChange::id).get().await?;
    let statuses: Vec<_> = history.iter().map(|change| change.new_status).collect();
    assert_eq!(statuses, [OrderStatus::PendingPayment, OrderStatus::Paid]);

    // Paid units stay out of stock.
    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 3);
    mail.assert_queued::<OrderPaid>();

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_again" }))
        .await
        .assert_invalid_messages(&[("token_id", "ya está pagado")]);
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn a_declined_card_can_be_retried(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.culqi.com/v2/charges",
        client::sequence()
            .push(
                client::response()
                    .status(402)
                    .json(json!({ "object": "error", "user_message": "Tu tarjeta no tiene fondos suficientes." })),
            )
            .push(successful_charge),
    );
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 1, "40").await;

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_sinfondos" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("token_id", "Tu tarjeta no tiene fondos suficientes.")]);

    let order = Order::query().first().await?.unwrap();
    assert_eq!(order.status, OrderStatus::PendingPayment);
    assert_eq!(order.payment_status, PaymentStatus::Failed);

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "ype_test_yape1" }))
        .await
        .assert_ok();

    let payments = Payment::query().order_by(Payment::id).get().await?;
    assert_eq!(payments.len(), 2);
    assert_eq!(payments[0].status, PaymentStatus::Failed);
    assert_eq!(payments[1].status, PaymentStatus::Paid);
    assert_eq!(payments[1].payment_method, "yape");

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn a_bank_authentication_request_is_not_a_payment(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.culqi.com/v2/charges",
        client::response().status(200).json(json!({ "action_code": "REVIEW" })),
    );
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 1, "40").await;

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_3ds" }))
        .await
        .assert_invalid_messages(&[("token_id", "verificación adicional")]);

    assert_eq!(
        Order::query().first().await?.unwrap().status,
        OrderStatus::PendingPayment
    );

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn an_unanswered_charge_is_settled_by_the_webhook_once(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 1, "40").await;
    let order_id = placed["id"].as_u64().unwrap();

    let http = client::fake()
        .with(
            "api.culqi.com/v2/charges/chr_test_late",
            charge_lookup("chr_test_late", "4000", order_id),
        )
        .with("api.culqi.com/v2/charges", client::failed_connection());

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_timeout" }))
        .await
        .assert_status(202)
        .assert_json_path("status", "processing");

    // A payment still being confirmed keeps its order past the deadline.
    app.travel(2.hours());
    assert_eq!(expire_unpaid_orders().await?, 0);
    assert_eq!(
        Order::find_or_fail(order_id).await?.payment_status,
        PaymentStatus::Processing
    );

    let event = json!({
        "object": "event",
        "id": "evt_test_1",
        "type": "charge.creation.succeeded",
        "data": r#"{"object":"charge","id":"chr_test_late","amount":1}"#,
    });

    for _ in 0..2 {
        app.post("/api/webhooks/culqi").json(event.clone()).await.assert_ok();
    }

    let order = Order::find_or_fail(order_id).await?;
    assert_eq!(order.status, OrderStatus::Paid);
    assert_eq!(order.payment_status, PaymentStatus::Paid);

    let paid: Vec<_> = Payment::query()
        .filter(Payment::status.eq(PaymentStatus::Paid))
        .get()
        .await?;
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0].provider_payment_id.as_deref(), Some("chr_test_late"));

    let events = PaymentWebhookEvent::query().get().await?;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].processing_status, WebhookProcessing::Processed);

    // The repeat was answered without asking Culqi again.
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn webhooks_only_trust_what_culqi_confirms(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (_, placed) = place_order(&app, &tenant, &variant, 1, "40").await;
    let order_id = placed["id"].as_u64().unwrap();

    let _http = client::fake()
        .with("api.culqi.com/v2/charges/chr_test_forged", 404)
        .with(
            "api.culqi.com/v2/charges/chr_test_cheap",
            charge_lookup("chr_test_cheap", "100", order_id),
        );

    // Someone posts a made-up event: Culqi doesn't know the charge.
    app.post("/api/webhooks/culqi")
        .json(json!({ "id": "evt_forged", "type": "charge.creation.succeeded", "data": { "id": "chr_test_forged" } }))
        .await
        .assert_ok();

    // A real charge for less than the order total doesn't pay it.
    app.post("/api/webhooks/culqi")
        .json(json!({ "id": "evt_cheap", "type": "charge.creation.succeeded", "data": { "id": "chr_test_cheap" } }))
        .await
        .assert_ok();

    let order = Order::find_or_fail(order_id).await?;
    assert_eq!(order.status, OrderStatus::PendingPayment);
    assert_eq!(order.payment_status, PaymentStatus::Pending);

    let notes: Vec<_> = PaymentWebhookEvent::query()
        .order_by(PaymentWebhookEvent::id)
        .get()
        .await?
        .into_iter()
        .map(|event| (event.processing_status, event.processing_note.unwrap_or_default()))
        .collect();
    assert_eq!(notes[0].0, WebhookProcessing::Ignored);
    assert!(notes[1].1.contains("Importe distinto"));

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn unpaid_orders_expire_and_give_their_stock_back(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Taza", "25", 2).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 2, "50").await;
    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 0);

    app.travel(29.minutes());
    assert_eq!(expire_unpaid_orders().await?, 0);

    app.travel(2.minutes());
    assert_eq!(expire_unpaid_orders().await?, 1);

    let order = Order::query().first().await?.unwrap();
    assert_eq!(order.status, OrderStatus::Cancelled);
    assert_eq!(order.payment_status, PaymentStatus::Expired);
    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 2);

    let _http = client::fake().with("api.culqi.com/*", successful_charge);
    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_late" }))
        .await
        .assert_invalid_messages(&[("token_id", "ya no se puede pagar")]);

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn the_last_unit_goes_to_one_buyer(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Figura única", "300", 1).await?;
    let url = format!("/tienda/{}/api/carrito/items", tenant.slug);

    let first = app
        .post(&url)
        .json(json!({ "variant_id": variant.id, "quantity": 1 }))
        .await;
    let second = app
        .post(&url)
        .json(json!({ "variant_id": variant.id, "quantity": 1 }))
        .await;

    let checkout = format!("/tienda/{}/api/pedidos", tenant.slug);
    let (a, b) = tokio::join!(
        app.post(&checkout)
            .with_cookies_from(&first)
            .json(support::checkout_form("300")),
        app.post(&checkout)
            .with_cookies_from(&second)
            .json(support::checkout_form("300")),
    );

    let mut statuses = [a.status().as_u16(), b.status().as_u16()];
    statuses.sort();
    assert_eq!(statuses, [201, 422]);
    assert_eq!(Order::query().get().await?.len(), 1);
    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 0);

    Ok(())
}

#[laravel::test(app = app_with_culqi)]
async fn only_the_buyer_can_pay_an_order(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.culqi.com/*", successful_charge);
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 1, "40").await;

    app.post(pay_url(&tenant, &placed))
        .json(json!({ "token_id": "tkn_test_stranger" }))
        .await
        .assert_not_found();

    app.post(pay_url(&other, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_wrongstore" }))
        .await
        .assert_not_found();

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "4111111111111111" }))
        .await
        .assert_invalid(&["token_id"]);

    assert!(Payment::query().get().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn without_culqi_keys_orders_wait_and_cannot_be_paid_online(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (session, placed) = place_order(&app, &tenant, &variant, 1, "40").await;
    assert!(placed["pay_before"].is_null());

    app.post(pay_url(&tenant, &placed))
        .with_cookies_from(&session)
        .json(json!({ "token_id": "tkn_test_abc" }))
        .await
        .assert_invalid_messages(&[("token_id", "no están disponibles")]);

    app.travel(1.day());
    assert_eq!(expire_unpaid_orders().await?, 0);

    Ok(())
}

fn app_with_live_keys() -> Application {
    app::testing::configure()
        .with_envs([
            ("CULQI_PUBLIC_KEY", "pk_live_real"),
            ("CULQI_SECRET_KEY", "sk_live_real"),
        ])
        .create()
}

fn app_with_live_payments_enabled() -> Application {
    app::testing::configure()
        .with_envs([
            ("CULQI_PUBLIC_KEY", "pk_live_real"),
            ("CULQI_SECRET_KEY", "sk_live_real"),
            ("CULQI_LIVE_ENABLED", "true"),
        ])
        .create()
}

#[laravel::test(app = app_with_live_keys)]
async fn live_keys_are_refused_unless_enabled() {
    assert!(!app::payments::culqi::is_enabled());
    assert_eq!(app::payments::culqi::public_key(), None);
}

#[laravel::test(app = app_with_live_payments_enabled)]
async fn live_keys_work_once_enabled() {
    assert!(app::payments::culqi::is_enabled());
}
