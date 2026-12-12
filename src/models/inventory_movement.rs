use laravel::db;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::models::{ProductVariant, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MovementType {
    In,
    Out,
    Adjustment,
    Reservation,
    Release,
}

/// An append-only line of a variant's stock ledger. `quantity` is signed: entries add, exits
/// subtract, and `stock_after` records the balance the movement left behind.
#[model(table = "inventory_movements")]
pub struct InventoryMovement {
    pub id: u64,
    pub tenant_id: u64,
    pub variant_id: u64,
    pub movement_type: MovementType,
    pub quantity: i32,
    pub stock_after: i32,
    pub reference_type: Option<String>,
    pub reference_id: Option<u64>,
    pub notes: Option<String>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "variant_id")]
    pub variant: BelongsTo<ProductVariant>,
    #[belongs_to(foreign_key = "created_by")]
    pub author: BelongsTo<Option<User>>,
}

/// A stock change requested by a person or by another module (an order, later on).
pub struct StockChange {
    pub movement_type: MovementType,
    /// Units moved. For an adjustment, the counted stock the variant should end with.
    pub quantity: i32,
    pub notes: Option<String>,
    pub created_by: Option<u64>,
    /// What caused the movement, such as `("order", 42)`.
    pub reference: Option<(&'static str, u64)>,
}

impl InventoryMovement {
    /// Applies a stock change to a variant and records it in the ledger, in one transaction.
    ///
    /// The variant row stays locked until the movement is written, so two concurrent sales can't
    /// both take the last unit, and stock never goes below zero.
    pub async fn record(variant_id: u64, change: StockChange) -> laravel::Result<Self> {
        db::transaction(async |_| {
            let mut variant = ProductVariant::query()
                .filter(ProductVariant::id.eq(variant_id))
                .lock_for_update()
                .first()
                .await?
                .or_abort(404)?;

            let current = variant.stock_quantity;
            let delta = match change.movement_type {
                MovementType::In | MovementType::Release => change.quantity,
                MovementType::Out | MovementType::Reservation => -change.quantity,
                MovementType::Adjustment => change.quantity - current,
            };

            if delta == 0 {
                invalid!(quantity => "El stock ya tiene esa cantidad.");
            }

            let stock_after = current + delta;
            if stock_after < 0 {
                invalid!(quantity => format!("No hay stock suficiente. Disponible: {current}."));
            }

            update!(variant {
                stock_quantity: stock_after
            })
            .await?;

            let movement = create!(InventoryMovement {
                tenant_id: variant.tenant_id,
                variant_id,
                movement_type: change.movement_type,
                quantity: delta,
                stock_after,
                notes: change.notes.as_deref(),
                created_by: change.created_by,
                reference_type: change.reference.map(|(kind, _)| kind),
                reference_id: change.reference.map(|(_, id)| id),
            })
            .await?;

            Ok(movement)
        })
        .await
    }
}
