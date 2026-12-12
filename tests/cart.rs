mod support;

use app::models::{CartItem, Tenant};
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use support::product_in;

#[laravel::test]
async fn visitors_add_items_and_repeated_adds_merge(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Figura Goku", "129.90", 5).await?;
    let url = format!("/tienda/{}/api/carrito/items", tenant.slug);

    let first = app
        .post(&url)
        .json(json!({ "variant_id": variant.id, "quantity": 2 }))
        .await;
    first
        .assert_ok()
        .assert_json_path("item_count", 2)
        .assert_json_path("subtotal", "259.80")
        .assert_json_path("items.0.product_name", "Figura Goku")
        .assert_json_path("has_issues", false);

    app.post(&url)
        .with_cookies_from(&first)
        .json(json!({ "variant_id": variant.id, "quantity": 1 }))
        .await
        .assert_ok()
        .assert_json_count_at("items", 1)
        .assert_json_path("items.0.quantity", 3);

    app.post(&url)
        .with_cookies_from(&first)
        .json(json!({ "variant_id": variant.id, "quantity": 3 }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("quantity", "Solo quedan 5 unidades.")]);

    app.get(format!("/tienda/{}/api/carrito", tenant.slug))
        .with_cookies_from(&first)
        .header("accept", "application/json")
        .await
        .assert_json_path("item_count", 3);

    Ok(())
}

#[laravel::test]
async fn unsellable_or_foreign_variants_cannot_be_added(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (mut inactive, inactive_variant) = product_in(&tenant, "Retirado", "10", 5).await?;
    update!(inactive { is_active: false }).await?;
    let (_, sold_out) = product_in(&tenant, "Agotado", "10", 0).await?;
    let (_, foreign) = product_in(&other, "Ajeno", "10", 5).await?;
    let url = format!("/tienda/{}/api/carrito/items", tenant.slug);

    app.post(&url)
        .json(json!({ "variant_id": inactive_variant.id, "quantity": 1 }))
        .await
        .assert_invalid_messages(&[("quantity", "ya no está disponible")]);
    app.post(&url)
        .json(json!({ "variant_id": sold_out.id, "quantity": 1 }))
        .await
        .assert_invalid_messages(&[("quantity", "Agotado")]);
    app.post(&url)
        .json(json!({ "variant_id": foreign.id, "quantity": 1 }))
        .await
        .assert_invalid(&["variant_id"]);
    app.post(&url)
        .json(json!({ "variant_id": sold_out.id, "quantity": 0 }))
        .await
        .assert_invalid_messages(&[("quantity", "La cantidad mínima es 1.")]);

    Ok(())
}

#[laravel::test]
async fn only_the_owner_of_a_cart_can_change_its_items(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (_, variant) = product_in(&tenant, "Taza", "25", 10).await?;

    let added = app
        .post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(json!({ "variant_id": variant.id, "quantity": 1 }))
        .await;
    let item_id = added.json()["items"][0]["id"].as_u64().unwrap();
    let item_url = format!("/tienda/{}/api/carrito/items/{item_id}", tenant.slug);

    app.patch(&item_url)
        .json(json!({ "quantity": 4 }))
        .await
        .assert_not_found();
    app.delete(&item_url).await.assert_not_found();

    app.patch(&item_url)
        .with_cookies_from(&added)
        .json(json!({ "quantity": 4 }))
        .await
        .assert_ok()
        .assert_json_path("items.0.quantity", 4)
        .assert_json_path("subtotal", "100.00");

    app.delete(&item_url)
        .with_cookies_from(&added)
        .await
        .assert_ok()
        .assert_json_path("item_count", 0);
    assert!(CartItem::query().get().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_cart_shows_current_prices_and_flags_stock_problems(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (mut product, mut variant) = product_in(&tenant, "Polo", "40", 3).await?;

    let added = app
        .post(format!("/tienda/{}/api/carrito/items", tenant.slug))
        .json(json!({ "variant_id": variant.id, "quantity": 3 }))
        .await;

    update!(product {
        base_price: "45.50".parse::<Decimal>()?
    })
    .await?;
    update!(variant { stock_quantity: 1 }).await?;

    app.get(format!("/tienda/{}/api/carrito", tenant.slug))
        .with_cookies_from(&added)
        .header("accept", "application/json")
        .await
        .assert_json_path("items.0.unit_price", "45.50")
        .assert_json_path("subtotal", "136.50")
        .assert_json_path("items.0.issue", "Solo queda 1 unidad.")
        .assert_json_path("has_issues", true);

    Ok(())
}
