mod support;

use app::models::{ProductImage, Role, Tenant};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use support::{member_of, product_in};

#[laravel::test]
async fn the_first_image_becomes_primary_and_deleting_it_promotes_the_next(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (product, _) = product_in(&tenant, "Polo", "30", 0).await?;
    let url = format!("/panel/api/products/{}/images", product.id);

    let first = app
        .post(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("image", Attachment::fake_image("frente.png", 40, 40))
        .await;
    first.assert_created().assert_json_path("is_primary", true);
    let first_id = first.json()["id"].as_u64().expect("id");

    app.post(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("image", Attachment::fake_image("espalda.png", 40, 40))
        .await
        .assert_created()
        .assert_json_path("is_primary", false)
        .assert_json_path("sort_order", 1);

    let stored = ProductImage::find_or_fail(first_id).await?;
    assert!(
        stored
            .image_path
            .starts_with(&format!("tenants/{}/products/{}/", tenant.id, product.id))
    );
    disk.assert_exists(&stored.image_path).await;

    app.delete(format!("/panel/api/images/{first_id}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_no_content();

    disk.assert_missing(&stored.image_path).await;
    let remaining = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .get()
        .await?;
    assert_eq!(remaining.len(), 1);
    assert!(remaining[0].is_primary);

    Ok(())
}

#[laravel::test]
async fn choosing_a_primary_image_unsets_the_previous_one(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (product, _) = product_in(&tenant, "Polo", "30", 0).await?;
    let url = format!("/panel/api/products/{}/images", product.id);

    for name in ["a.png", "b.png"] {
        app.post(&url)
            .acting_as(&admin)
            .header("accept", "application/json")
            .attach("image", Attachment::fake_image(name, 10, 10))
            .await
            .assert_created();
    }

    let images = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::id)
        .get()
        .await?;

    app.patch(format!("/panel/api/images/{}", images[1].id))
        .acting_as(&admin)
        .json(json!({ "is_primary": true }))
        .await
        .assert_ok()
        .assert_json_path("is_primary", true);

    assert!(!ProductImage::find_or_fail(images[0].id).await?.is_primary);

    Ok(())
}

#[laravel::test]
async fn only_real_images_of_your_own_products_are_accepted(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (product, _) = product_in(&tenant, "Polo", "30", 0).await?;
    let (foreign, _) = product_in(&other, "Ajeno", "30", 0).await?;

    app.post(format!("/panel/api/products/{}/images", product.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("image", Attachment::from_data("<svg></svg>", "logo.png"))
        .await
        .assert_invalid_messages(&[("image", "El archivo debe ser una imagen JPG, PNG, GIF o WebP.")]);

    app.post(format!("/panel/api/products/{}/images", foreign.id))
        .acting_as(&admin)
        .header("accept", "application/json")
        .attach("image", Attachment::fake_image("x.png", 10, 10))
        .await
        .assert_not_found();

    Ok(())
}
