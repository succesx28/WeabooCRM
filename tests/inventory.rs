mod support;

use app::models::{InventoryMovement, ProductVariant, Role, Tenant};
use laravel::testing::prelude::*;
use support::{member_of, product_in};

#[laravel::test]
async fn entries_exits_and_counts_update_stock_and_the_ledger(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, variant) = product_in(&tenant, "Polo", "30", 0).await?;
    let url = format!("/panel/api/variants/{}/movements", variant.id);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "in", "quantity": 10, "notes": "Compra a proveedor" }))
        .await
        .assert_created()
        .assert_json_path("movement.quantity", 10)
        .assert_json_path("movement.stock_after", 10)
        .assert_json_path("movement.author_name", admin.name.clone())
        .assert_json_path("variant.stock_quantity", 10);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "out", "quantity": 3 }))
        .await
        .assert_created()
        .assert_json_path("movement.quantity", -3)
        .assert_json_path("variant.stock_quantity", 7);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "adjustment", "quantity": 5, "notes": "Conteo físico" }))
        .await
        .assert_created()
        .assert_json_path("movement.quantity", -2)
        .assert_json_path("variant.stock_quantity", 5);

    app.get(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 3)
        .assert_json_path("data.0.movement_type", "adjustment")
        .assert_json_path("data.2.notes", "Compra a proveedor");

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 5);

    Ok(())
}

#[laravel::test]
async fn stock_never_goes_below_zero(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, variant) = product_in(&tenant, "Taza", "15", 2).await?;

    app.post(format!("/panel/api/variants/{}/movements", variant.id))
        .acting_as(&admin)
        .json(json!({ "movement_type": "out", "quantity": 3 }))
        .await
        .assert_invalid_messages(&[("quantity", "No hay stock suficiente. Disponible: 2.")]);

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 2);
    assert!(
        InventoryMovement::query()
            .filter(InventoryMovement::variant_id.eq(variant.id))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn manual_movements_need_a_valid_type_and_quantity(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, variant) = product_in(&tenant, "Gorra", "20", 4).await?;
    let url = format!("/panel/api/variants/{}/movements", variant.id);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "reservation", "quantity": 1 }))
        .await
        .assert_invalid_messages(&[("movement_type", "Elige un tipo de movimiento válido.")]);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "in", "quantity": 0 }))
        .await
        .assert_invalid_messages(&[("quantity", "La cantidad debe ser mayor que cero.")]);

    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "movement_type": "adjustment", "quantity": 4 }))
        .await
        .assert_invalid_messages(&[("quantity", "El stock ya tiene esa cantidad.")]);

    Ok(())
}

#[laravel::test]
async fn sellers_see_movements_but_cannot_record_them(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let (_, variant) = product_in(&tenant, "Polo", "30", 4).await?;
    let url = format!("/panel/api/variants/{}/movements", variant.id);

    app.get(&url)
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_ok();

    app.post(&url)
        .acting_as(&seller)
        .json(json!({ "movement_type": "out", "quantity": 1 }))
        .await
        .assert_forbidden();

    assert_eq!(ProductVariant::find_or_fail(variant.id).await?.stock_quantity, 4);

    Ok(())
}
