use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;

use super::product_variants::VariantResource;
use crate::http::tenancy::Tenancy;
use crate::models::{
    AuditAction, AuditEntity, InventoryMovement, MovementType, Permission, Product, ProductVariant, StockChange,
};

#[laravel::query]
pub struct MovementFilters {
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 15]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewMovement {
    #[validate(invalid = "Elige un tipo de movimiento válido.")]
    movement_type: MovementType,
    #[validate(
        required.message("Ingresa la cantidad."),
        min_value(0).message("La cantidad no puede ser negativa."),
        max_value(1000000)
    )]
    quantity: i32,
    #[validate(max_length(500))]
    notes: Option<String>,
}

#[derive(Serialize)]
pub struct MovementResource {
    id: u64,
    movement_type: MovementType,
    quantity: i32,
    stock_after: i32,
    notes: Option<String>,
    reference_type: Option<String>,
    reference_id: Option<u64>,
    author_name: Option<String>,
    created_at: Timestamp,
}

impl From<InventoryMovement> for MovementResource {
    fn from(movement: InventoryMovement) -> Self {
        Self {
            id: movement.id,
            author_name: movement.author.as_ref().map(|author| author.name.clone()),
            movement_type: movement.movement_type,
            quantity: movement.quantity,
            stock_after: movement.stock_after,
            notes: movement.notes,
            reference_type: movement.reference_type,
            reference_id: movement.reference_id,
            created_at: movement.created_at,
        }
    }
}

#[derive(Serialize)]
pub struct RecordedMovement {
    movement: MovementResource,
    variant: VariantResource,
}

pub async fn index(
    tenancy: Tenancy,
    product_variant: ProductVariant,
    Query(filters): Query<MovementFilters>,
) -> laravel::Result<Json<Paginator<MovementResource>>> {
    tenancy.ensure_owns(product_variant.tenant_id)?;
    tenancy.authorize(Permission::ViewCatalog)?;

    let page = InventoryMovement::query()
        .with(InventoryMovement::author)
        .filter(InventoryMovement::variant_id.eq(product_variant.id))
        .order_by(InventoryMovement::id.desc())
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(MovementResource::from);

    Ok(Json(page))
}

/// Records a manual entry, exit, or stock count. Reservations and releases come only from orders.
pub async fn store(
    tenancy: Tenancy,
    product_variant: ProductVariant,
    Valid(input): Valid<NewMovement>,
) -> laravel::Result<(StatusCode, Json<RecordedMovement>)> {
    tenancy.ensure_owns(product_variant.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    match input.movement_type {
        MovementType::In | MovementType::Out if input.quantity == 0 => {
            invalid!(quantity => "La cantidad debe ser mayor que cero.");
        }
        MovementType::Reservation | MovementType::Release => {
            invalid!(movement_type => "Elige un tipo de movimiento válido.");
        }
        _ => {}
    }

    let movement = InventoryMovement::record(
        product_variant.id,
        StockChange {
            reference: None,
            movement_type: input.movement_type,
            quantity: input.quantity,
            notes: input.notes.clone(),
            created_by: Some(tenancy.user.id),
        },
    )
    .await?;
    tenancy
        .audit(
            AuditAction::StockAdjusted,
            (AuditEntity::ProductVariant, product_variant.id),
            serde_json::json!({
                "movement_type": input.movement_type,
                "quantity": input.quantity,
                "notes": input.notes,
            }),
        )
        .await?;

    let movement = InventoryMovement::query()
        .with(InventoryMovement::author)
        .find_or_fail(movement.id)
        .await?;
    let variant = ProductVariant::find_or_fail(product_variant.id).await?;
    let product = Product::find_or_fail(variant.product_id).await?;

    Ok((
        StatusCode::CREATED,
        Json(RecordedMovement {
            movement: movement.into(),
            variant: VariantResource::new(&variant, &product.base_price),
        }),
    ))
}
