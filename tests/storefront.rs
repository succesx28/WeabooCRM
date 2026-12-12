mod support;

use app::models::{Tenant, VariantAttribute};
use laravel::db::Json;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use support::{category_in, product_in};

#[laravel::test]
async fn the_store_lists_only_visible_products_of_its_tenant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let mut hidden_category = category_in(&tenant, "Oculta").await?;
    update!(hidden_category { is_active: false }).await?;

    product_in(&tenant, "Polo visible", "30", 3).await?;
    let (mut inactive, _) = product_in(&tenant, "Polo inactivo", "30", 3).await?;
    update!(inactive { is_active: false }).await?;
    let (mut in_hidden, _) = product_in(&tenant, "Polo de categoría oculta", "30", 3).await?;
    update!(in_hidden {
        category_id: Some(hidden_category.id)
    })
    .await?;
    product_in(&other, "Polo de otra tienda", "30", 3).await?;

    app.get(format!("/tienda/{}", tenant.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("store/Catalog")
        .equals("store.name", tenant.name.clone())
        .equals("categories", json!([]));

    app.get(format!("/tienda/{}/api/productos", tenant.slug))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "Polo visible")
        .assert_json_path("data.0.price_from", "30.00")
        .assert_json_path("data.0.in_stock", true);

    app.get(format!("/tienda/{}/productos/{}", tenant.slug, inactive.slug))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_product_page_shows_active_variants_with_final_prices(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (product, _) = product_in(&tenant, "Polera", "80", 0).await?;

    let attributes = Json(vec![VariantAttribute {
        name: "talla".into(),
        value: "XL".into(),
    }]);
    create!(app::models::ProductVariant {
        tenant_id: tenant.id,
        product_id: product.id,
        name: "XL",
        price: Some("95.50".parse::<Decimal>()?),
        stock_quantity: 2,
        attributes,
    })
    .await?;

    let empty = Json(Vec::new());
    create!(app::models::ProductVariant {
        tenant_id: tenant.id,
        product_id: product.id,
        name: "Retirada",
        price: None::<Decimal>,
        attributes: empty,
        is_active: false,
    })
    .await?;

    app.get(format!("/tienda/{}/productos/{}", tenant.slug, product.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("store/Product")
        .equals("product.name", "Polera")
        .equals("product.variants.0.price", "80.00")
        .equals("product.variants.0.stock_quantity", 0)
        .equals("product.variants.1.price", "95.50")
        .equals("product.variants.1.attributes.0.value", "XL")
        .has_count("product.variants", 2);

    app.get(format!("/tienda/{}/api/productos", tenant.slug))
        .header("accept", "application/json")
        .await
        .assert_json_path("data.0.price_from", "80.00")
        .assert_json_path("data.0.has_price_range", true);

    Ok(())
}

#[laravel::test]
async fn a_store_cannot_show_another_stores_product_or_an_inactive_store(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let closed = Tenant::factory().inactive().create().await?;
    let (foreign, _) = product_in(&other, "Ajeno", "10", 1).await?;

    app.get(format!("/tienda/{}/productos/{}", tenant.slug, foreign.slug))
        .await
        .assert_not_found();
    app.get(format!("/tienda/{}", closed.slug)).await.assert_not_found();
    app.get("/tienda/no-existe").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_store_filters_by_category_and_search(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mugs = category_in(&tenant, "Tazas").await?;
    let (mut mug, _) = product_in(&tenant, "Taza anime", "25", 1).await?;
    update!(mug {
        category_id: Some(mugs.id)
    })
    .await?;
    product_in(&tenant, "Polo anime", "40", 0).await?;

    let list = |query: String| {
        app.get(format!("/tienda/{}/api/productos?{query}", tenant.slug))
            .header("accept", "application/json")
    };

    list(format!("category={}", mugs.slug))
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "Taza anime");
    list("search=anime".into()).await.assert_json_path("total", 2);
    list("search=polo".into())
        .await
        .assert_json_path("data.0.in_stock", false);

    Ok(())
}

#[laravel::test]
async fn the_demo_store_is_browsable_after_seeding(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;

    app.get("/tienda/weaboo-demo/api/productos")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 4)
        .assert_json_path("data.0.name", "Polo Attack on Titan")
        .assert_json_path("data.0.price_from", "45.00")
        .assert_json_path("data.0.has_price_range", true);

    app.get("/tienda/weaboo-demo/api/productos?featured=true")
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.slug", "polo-attack-on-titan");

    app.get("/tienda/weaboo-demo/productos/polo-attack-on-titan")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("product.variants.1.stock_quantity", 10)
        .equals("product.variants.2.price", "49.00");

    Ok(())
}
