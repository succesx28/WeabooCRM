mod support;

use app::models::{InventoryMovement, Product, ProductVariant, Role, Tenant};
use laravel::model::update;
use laravel::testing::prelude::*;
use support::{category_in, member_of, product_in};

#[laravel::test]
async fn sellers_can_browse_the_catalog_but_not_change_it(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    app.get("/panel/catalogo/productos")
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_inertia()
        .component("panel/catalog/products/Index")
        .equals("can_manage", false);

    app.post("/panel/api/products")
        .acting_as(&seller)
        .json(json!({ "name": "Polo", "base_price": "39.90" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn delivery_operators_cannot_see_the_catalog(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let operator = member_of(&tenant, Role::DeliveryOperator).await?;

    app.get("/panel/catalogo/productos")
        .acting_as(&operator)
        .await
        .assert_forbidden();
    app.get("/panel/api/products")
        .acting_as(&operator)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn creating_a_product_makes_a_default_variant_with_its_initial_stock(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let category = category_in(&tenant, "Polos").await?;

    let response = app
        .post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({
            "name": "Polo Básico Ñandú",
            "category_id": category.id,
            "base_price": "39.90",
            "sku": "pol-001",
            "initial_stock": 12,
        }))
        .await;

    response
        .assert_created()
        .assert_json_path("slug", "polo-basico-nandu")
        .assert_json_path("sku", "POL-001")
        .assert_json_path("base_price", "39.90")
        .assert_json_path("variants.0.name", "Estándar")
        .assert_json_path("variants.0.price", serde_json::Value::Null)
        .assert_json_path("variants.0.final_price", "39.90")
        .assert_json_path("variants.0.stock_quantity", 12);

    let product = Product::query()
        .filter(Product::tenant_id.eq(tenant.id))
        .first()
        .await?
        .expect("product");
    let variant = ProductVariant::query()
        .filter(ProductVariant::product_id.eq(product.id))
        .first()
        .await?
        .expect("variant");
    let movements = InventoryMovement::query()
        .filter(InventoryMovement::variant_id.eq(variant.id))
        .get()
        .await?;

    assert_eq!(movements.len(), 1);
    assert_eq!(movements[0].quantity, 12);
    assert_eq!(movements[0].stock_after, 12);
    assert_eq!(movements[0].created_by, Some(admin.id));

    app.post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({ "name": "Polo básico ñandú", "base_price": 10 }))
        .await
        .assert_created()
        .assert_json_path("slug", "polo-basico-nandu-2");

    Ok(())
}

#[laravel::test]
async fn product_input_is_validated_in_spanish(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let foreign_category = category_in(&other, "Ajena").await?;

    app.post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({ "name": "", "base_price": "10.999" }))
        .await
        .assert_invalid_messages(&[
            ("name", "Ingresa el nombre."),
            ("base_price", "El precio admite hasta 2 decimales."),
        ]);

    app.post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({ "name": "Taza", "base_price": "-1" }))
        .await
        .assert_invalid_messages(&[("base_price", "El precio no puede ser negativo.")]);

    app.post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({ "name": "Taza", "base_price": "15", "category_id": foreign_category.id }))
        .await
        .assert_invalid_messages(&[("category_id", "Elige una categoría válida.")]);

    let (existing, _) = product_in(&tenant, "Gorra", "20", 0).await?;
    let mut existing = existing;
    update!(existing { sku: "GOR-1" }).await?;

    app.post("/panel/api/products")
        .acting_as(&admin)
        .json(json!({ "name": "Otra gorra", "base_price": "20", "sku": "gor-1" }))
        .await
        .assert_invalid_messages(&[("sku", "Ese SKU ya está en uso.")]);

    Ok(())
}

#[laravel::test]
async fn products_of_other_tenants_are_invisible(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    product_in(&tenant, "Propio", "10", 1).await?;
    let (foreign, foreign_variant) = product_in(&other, "Ajeno", "10", 5).await?;

    app.get("/panel/api/products")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "Propio");

    app.get(format!("/panel/api/products/{}", foreign.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    app.patch(format!("/panel/api/products/{}", foreign.id))
        .acting_as(&admin)
        .json(json!({ "name": "Robado" }))
        .await
        .assert_not_found();

    app.get(format!("/panel/catalogo/productos/{}", foreign.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    app.post(format!("/panel/api/variants/{}/movements", foreign_variant.id))
        .acting_as(&admin)
        .json(json!({ "movement_type": "out", "quantity": 5 }))
        .await
        .assert_not_found();

    assert_eq!(Product::find_or_fail(foreign.id).await?.name, "Ajeno");
    assert_eq!(
        ProductVariant::find_or_fail(foreign_variant.id).await?.stock_quantity,
        5
    );

    Ok(())
}

#[laravel::test]
async fn the_product_list_filters_and_paginates_on_the_server(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let mugs = category_in(&tenant, "Tazas").await?;

    for number in 1..=3 {
        let (mut product, _) = product_in(&tenant, &format!("Taza {number}"), "15", 2).await?;
        update!(product {
            category_id: Some(mugs.id)
        })
        .await?;
    }
    let (mut retired, _) = product_in(&tenant, "Polo viejo", "30", 0).await?;
    update!(retired { is_active: false }).await?;

    let list = |query: String| {
        app.get(format!("/panel/api/products?{query}"))
            .acting_as(&admin)
            .header("accept", "application/json")
    };

    list("search=taza".into()).await.assert_json_path("total", 3);
    list(format!("category_id={}", mugs.id))
        .await
        .assert_json_path("total", 3);
    list("status=inactive".into())
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "Polo viejo")
        .assert_json_path("data.0.stock_total", 0);
    list("per_page=2&page=2".into())
        .await
        .assert_json_path("total", 4)
        .assert_json_path("current_page", 2)
        .assert_json_count_at("data", 2);

    Ok(())
}

#[laravel::test]
async fn variants_inherit_the_base_price_unless_they_have_their_own(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (product, default_variant) = product_in(&tenant, "Polera", "80", 0).await?;

    app.post(format!("/panel/api/products/{}/variants", product.id))
        .acting_as(&admin)
        .json(json!({
            "name": "Talla XL",
            "price": "89.50",
            "attributes": [{ "name": "talla", "value": "XL" }],
            "initial_stock": 4,
        }))
        .await
        .assert_created()
        .assert_json_path("final_price", "89.50")
        .assert_json_path("stock_quantity", 4)
        .assert_json_path("attributes.0.value", "XL");

    app.patch(format!("/panel/api/products/{}", product.id))
        .acting_as(&admin)
        .json(json!({ "base_price": "75" }))
        .await
        .assert_ok()
        .assert_json_path("variants.0.id", default_variant.id)
        .assert_json_path("variants.0.final_price", "75.00")
        .assert_json_path("variants.1.final_price", "89.50");

    Ok(())
}

#[laravel::test]
async fn editing_a_variant_never_writes_its_stock(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, variant) = product_in(&tenant, "Llavero", "5", 3).await?;

    app.patch(format!("/panel/api/variants/{}", variant.id))
        .acting_as(&admin)
        .json(json!({ "name": "Llavero rojo", "stock_quantity": 999 }))
        .await
        .assert_ok()
        .assert_json_path("name", "Llavero rojo")
        .assert_json_path("stock_quantity", 3);

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 3);

    Ok(())
}

#[laravel::test]
async fn categories_are_managed_per_tenant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let foreign = category_in(&other, "Ajena").await?;

    let response = app
        .post("/panel/api/categories")
        .acting_as(&admin)
        .json(json!({ "name": "Ropa de Niños" }))
        .await;
    response
        .assert_created()
        .assert_json_path("slug", "ropa-de-ninos")
        .assert_json_path("products_count", 0);
    let id = response.json()["id"].as_u64().expect("id");

    app.patch(format!("/panel/api/categories/{id}"))
        .acting_as(&admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_ok()
        .assert_json_path("is_active", false)
        .assert_json_path("name", "Ropa de Niños");

    app.patch(format!("/panel/api/categories/{}", foreign.id))
        .acting_as(&admin)
        .json(json!({ "name": "Mía" }))
        .await
        .assert_not_found();

    app.post("/panel/api/categories")
        .acting_as(&seller)
        .json(json!({ "name": "Nueva" }))
        .await
        .assert_forbidden();

    app.get("/panel/api/categories/options")
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.name", "Ropa de Niños");

    Ok(())
}
