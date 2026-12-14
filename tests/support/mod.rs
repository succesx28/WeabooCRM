#![allow(dead_code)]

use app::models::{Category, Membership, Product, ProductVariant, Role, Tenant, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::numeric::Decimal;

pub async fn member_of(tenant: &Tenant, role: Role) -> laravel::Result<User> {
    let membership = Membership::factory()
        .for_(Membership::tenant, tenant)
        .role(role)
        .create()
        .await?;

    User::find_or_fail(membership.user_id).await
}

pub async fn category_in(tenant: &Tenant, name: &str) -> laravel::Result<Category> {
    let name = name.to_string();
    Category::factory()
        .for_(Category::tenant, tenant)
        .state(move |category, _| category.name(name.clone()))
        .create()
        .await
}

/// A product with its single default variant holding `stock` units.
pub async fn product_in(
    tenant: &Tenant,
    name: &str,
    price: &str,
    stock: i32,
) -> laravel::Result<(Product, ProductVariant)> {
    let base_price: Decimal = price.parse().expect("a decimal price");
    let name = name.to_string();
    let product = Product::factory()
        .for_(Product::tenant, tenant)
        .state(move |product, _| product.name(name.clone()).base_price(base_price.clone()))
        .create()
        .await?;

    let attributes = Json(Vec::new());
    let variant = create!(ProductVariant {
        tenant_id: tenant.id,
        product_id: product.id,
        name: "Estándar",
        price: None::<Decimal>,
        stock_quantity: stock,
        attributes,
    })
    .await?;

    Ok((product, variant))
}

/// Tomorrow in Lima, the first delivery date the store offers.
pub fn first_delivery_date() -> String {
    use laravel::time::{Dates, ToSpan};

    let today = laravel::now().in_tz("America/Lima").expect("Lima's time zone").date();
    today.plus(1.day()).to_string()
}

/// A complete checkout for a boleta with DNI, expecting `total`.
pub fn checkout_form(total: &str) -> serde_json::Value {
    serde_json::json!({
        "receipt_type": "boleta",
        "first_name": "Rosa",
        "last_name": "Quispe Mamani",
        "document_type": "dni",
        "document_number": "45678912",
        "email": "Rosa@Example.com",
        "phone": "987 654 321",
        "delivery": {
            "date": first_delivery_date(),
            "slot": "afternoon",
            "address": "Av. Arequipa 1234, dpto 502",
            "reference": "Frente al parque",
            "district": "Lince",
        },
        "notes": "Tocar el intercomunicador",
        "expected_total": total,
    })
}

/// Adds `quantity` units to a new visitor's cart and places the order, returning the response that
/// carries the visitor's session and the placed order's JSON.
pub async fn place_order(
    app: &laravel::Application,
    tenant: &Tenant,
    variant: &ProductVariant,
    quantity: i32,
    total: &str,
) -> (laravel::testing::TestResponse, serde_json::Value) {
    use laravel::testing::prelude::*;

    let session = app
        .post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(serde_json::json!({ "variant_id": variant.id, "quantity": quantity }))
        .await;
    let placed = app
        .post(format!("/tienda/{}/api/pedidos", tenant.slug))
        .with_cookies_from(&session)
        .json(checkout_form(total))
        .await;
    placed.assert_created();
    let body = placed.json();

    (placed, body)
}

/// A placed order for one S/ 120 figure, marked paid as the provider's confirmation would.
pub async fn paid_order(app: &laravel::Application, tenant: &Tenant) -> laravel::Result<app::models::Order> {
    use app::models::{Order, OrderStatus, PaymentStatus};
    use laravel::model::update;

    let (_, variant) = product_in(tenant, "Figura Goku", "120", 10).await?;
    let (_, placed) = place_order(app, tenant, &variant, 1, "120").await;
    let mut order = Order::find_or_fail(placed["id"].as_u64().unwrap()).await?;
    update!(order {
        status: OrderStatus::Paid,
        payment_status: PaymentStatus::Paid,
    })
    .await?;

    Ok(order)
}
