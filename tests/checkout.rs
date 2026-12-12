mod support;

use app::http::handlers::storefront::orders::unused_tracking_code;
use app::models::{
    Cart, CartStatus, ContactSource, Customer, Delivery, DocumentType, Order, OrderItem, OrderStatus, PaymentStatus,
    ProductVariant, Tenant, is_tracking_code, new_tracking_code, tracking_code_hash,
};
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use support::{checkout_form, product_in};

/// Adds the variant to a fresh visitor's cart, returning the response that carries the session.
async fn cart_with(app: &Application, tenant: &Tenant, variant: &ProductVariant, quantity: i32) -> TestResponse {
    app.post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(json!({ "variant_id": variant.id, "quantity": quantity }))
        .await
}

#[laravel::test]
async fn checkout_places_an_order_from_the_cart(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (product, figure) = product_in(&tenant, "Figura Goku", "129.90", 5).await?;
    let (_, mug) = product_in(&tenant, "Taza Totoro", "29.90", 10).await?;

    let session = cart_with(&app, &tenant, &figure, 2).await;
    app.post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .with_cookies_from(&session)
        .json(json!({ "variant_id": mug.id, "quantity": 1 }))
        .await
        .assert_ok();

    let placed = app
        .post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(checkout_form("289.70"))
        .await;
    placed
        .assert_created()
        .assert_json_path("order_number", "P-000001")
        .assert_json_path("grand_total", "289.70");

    let code = placed.json()["tracking_code"].as_str().unwrap().to_owned();
    assert!(is_tracking_code(&code));

    let order = Order::query().first().await?.unwrap();
    assert_eq!(order.tracking_code_hash, tracking_code_hash(&code)?);
    assert_ne!(order.tracking_code_hash, code);
    assert_eq!(order.status, OrderStatus::PendingPayment);
    assert_eq!(order.payment_status, PaymentStatus::Pending);
    assert_eq!(order.subtotal, "289.70".parse::<Decimal>()?);
    assert_eq!(order.currency, "PEN");
    assert_eq!(order.billing_name, "Rosa Quispe Mamani");
    assert_eq!(order.contact_email, "rosa@example.com");

    let items = OrderItem::query().order_by(OrderItem::id).get().await?;
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].product_name_snapshot, product.name);
    assert_eq!(items[0].variant_name_snapshot, "Estándar");
    assert_eq!(items[0].line_total, "259.80".parse::<Decimal>()?);

    let delivery = Delivery::query().first().await?.unwrap();
    assert_eq!(delivery.delivery_time_start, "14:00");
    assert_eq!(delivery.recipient_name, "Rosa Quispe Mamani");
    assert_eq!(delivery.province, "Lima");

    let customer = Customer::find_or_fail(order.customer_id).await?;
    assert_eq!(customer.document_type, DocumentType::Dni);
    assert_eq!(customer.document_number, "45678912");
    assert_eq!(customer.source, ContactSource::TiendaOnline);

    let cart = Cart::query().first().await?.unwrap();
    assert_eq!(cart.status, CartStatus::Converted);

    // The ordered units are held for the order; without online payment, until someone cancels it.
    assert_eq!(ProductVariant::find_or_fail(figure.id).await?.stock_quantity, 3);
    assert_eq!(order.reservation_expires_at, None);

    app.get(format!("/tienda/{}/api/carrito", tenant.slug))
        .with_cookies_from(&placed)
        .header("accept", "application/json")
        .await
        .assert_json_path("item_count", 0);

    Ok(())
}

#[laravel::test]
async fn checkout_charges_current_prices_and_rejects_a_stale_total(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (mut product, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let session = cart_with(&app, &tenant, &variant, 2).await;

    update!(product {
        base_price: "50".parse::<Decimal>()?
    })
    .await?;

    let url = format!("/tienda/{}/api/pedidos", tenant.slug);
    app.post(&url)
        .with_cookies_from(&session)
        .json(checkout_form("80.00"))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("expected_total", "Los precios de tu carrito cambiaron")]);

    app.post(&url)
        .with_cookies_from(&session)
        .json(checkout_form("1.00"))
        .await
        .assert_invalid(&["expected_total"]);

    assert!(Order::query().get().await?.is_empty());

    app.post(&url)
        .with_cookies_from(&session)
        .json(checkout_form("100"))
        .await
        .assert_created()
        .assert_json_path("grand_total", "100.00");

    Ok(())
}

#[laravel::test]
async fn checkout_rechecks_stock_and_an_empty_cart(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, mut variant) = product_in(&tenant, "Figura Luffy", "149", 3).await?;
    let session = cart_with(&app, &tenant, &variant, 3).await;
    let url = format!("/tienda/{}/api/pedidos", tenant.slug);

    update!(variant { stock_quantity: 2 }).await?;

    app.post(&url)
        .with_cookies_from(&session)
        .json(checkout_form("447"))
        .await
        .assert_invalid_messages(&[("cart", "Figura Luffy (Estándar): Solo quedan 2 unidades.")]);

    app.post(&url)
        .json(checkout_form("0"))
        .await
        .assert_invalid_messages(&[("cart", "Tu carrito está vacío.")]);

    assert!(Order::query().get().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn checkout_validates_customer_and_delivery_details(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let session = cart_with(&app, &tenant, &variant, 1).await;
    let url = format!("/tienda/{}/api/pedidos", tenant.slug);
    let post = |form: serde_json::Value| app.post(&url).with_cookies_from(&session).json(form);

    let mut factura = checkout_form("40");
    factura["receipt_type"] = json!("factura");
    post(factura.clone()).await.assert_invalid_messages(&[
        ("ruc", "Ingresa el RUC."),
        ("business_name", "Ingresa la razón social."),
    ]);

    factura["ruc"] = json!("30123456789");
    post(factura.clone())
        .await
        .assert_invalid_messages(&[("ruc", "11 dígitos")]);

    let mut short_dni = checkout_form("40");
    short_dni["document_number"] = json!("1234567");
    post(short_dni)
        .await
        .assert_invalid_messages(&[("document_number", "El DNI debe tener 8 dígitos.")]);

    let mut today = checkout_form("40");
    today["delivery"]["date"] = json!(laravel::now().in_tz("America/Lima")?.date().to_string());
    post(today)
        .await
        .assert_invalid_messages(&[("delivery.date", "fechas de entrega disponibles")]);

    let mut foreign_link = checkout_form("40");
    foreign_link["delivery"]["maps_url"] = json!("https://evil.example.com/maps?q=-12,-77");
    post(foreign_link)
        .await
        .assert_invalid_messages(&[("delivery.maps_url", "Google Maps")]);

    let mut half_point = checkout_form("40");
    half_point["delivery"]["latitude"] = json!("-12.05");
    post(half_point).await.assert_invalid(&["delivery.longitude"]);

    let mut missing = checkout_form("40");
    missing["delivery"]["address"] = json!("");
    missing["email"] = json!("no-es-correo");
    post(missing).await.assert_invalid_messages(&[
        ("delivery.address", "Ingresa la dirección de entrega."),
        ("email", "Ingresa un correo válido."),
    ]);

    assert!(Order::query().get().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_factura_order_bills_the_company_and_reads_the_maps_point(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let session = cart_with(&app, &tenant, &variant, 1).await;

    let mut form = checkout_form("40");
    form["receipt_type"] = json!("factura");
    form["ruc"] = json!("20123456789");
    form["business_name"] = json!("Otaku Store S.A.C.");
    form["delivery"]["maps_url"] = json!("https://www.google.com/maps/place/Lince/@-12.0833,-77.0367,16z");

    app.post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(form)
        .await
        .assert_created();

    let order = Order::query().first().await?.unwrap();
    assert_eq!(order.billing_document_type, DocumentType::Ruc);
    assert_eq!(order.billing_document_number, "20123456789");
    assert_eq!(order.billing_name, "Otaku Store S.A.C.");

    let delivery = Delivery::query().first().await?.unwrap();
    assert_eq!(delivery.latitude, Some("-12.0833".parse::<Decimal>()?));
    assert_eq!(delivery.longitude, Some("-77.0367".parse::<Decimal>()?));

    Ok(())
}

#[laravel::test]
async fn order_numbers_count_per_store_and_returning_customers_are_reused(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 10).await?;
    let (_, other_variant) = product_in(&other, "Taza", "20", 10).await?;

    for _ in 0..2 {
        let session = cart_with(&app, &tenant, &variant, 1).await;
        app.post(format!("/tienda/{}/api/pedidos", tenant.slug))
            .with_cookies_from(&session)
            .json(checkout_form("40"))
            .await
            .assert_created();
    }

    let session = cart_with(&app, &other, &other_variant, 1).await;
    app.post(format!("/tienda/{}/api/pedidos", other.slug))
        .with_cookies_from(&session)
        .json(checkout_form("20"))
        .await
        .assert_created()
        .assert_json_path("order_number", "P-000001");

    let numbers: Vec<String> = Order::query()
        .filter(Order::tenant_id.eq(tenant.id))
        .order_by(Order::id)
        .get()
        .await?
        .into_iter()
        .map(|order| order.order_number)
        .collect();
    assert_eq!(numbers, ["P-000001", "P-000002"]);

    // Same DNI: one customer per store.
    assert_eq!(Customer::query().get().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn tracking_codes_are_random_digits_and_collisions_draw_again(app: Application) -> laravel::Result<()> {
    let codes: std::collections::HashSet<String> = (0..200).map(|_| new_tracking_code().unwrap()).collect();
    assert_eq!(codes.len(), 200);
    assert!(codes.iter().all(|code| is_tracking_code(code)));

    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let session = cart_with(&app, &tenant, &variant, 1).await;
    let placed = app
        .post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(checkout_form("40"))
        .await;
    let taken = placed.json()["tracking_code"].as_str().unwrap().to_owned();

    // A taken code is replaced, and the code returned is the one whose hash is returned.
    let (code, hash) = unused_tracking_code(taken.clone()).await?;
    assert_ne!(code, taken);
    assert_eq!(hash, tracking_code_hash(&code)?);

    let (free, free_hash) = unused_tracking_code("0000000000000001".into()).await?;
    assert_eq!(free, "0000000000000001");
    assert_eq!(free_hash, tracking_code_hash("0000000000000001")?);

    Ok(())
}
