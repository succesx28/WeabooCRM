use laravel::model::{BelongsTo, HasMany, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{Product, ProductVariant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CartStatus {
    Active,
    Converted,
}

/// A visitor's cart in one store. The browser's session holds a random token, and only its hash
/// is stored, so a leaked table can't be used to hijack carts.
#[model]
pub struct Cart {
    pub id: u64,
    pub tenant_id: u64,
    pub customer_id: Option<u64>,
    pub session_token_hash: String,
    pub status: CartStatus,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub items: HasMany<CartItem>,
}

impl Cart {
    pub fn token_hash(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }
}

#[model(table = "cart_items")]
pub struct CartItem {
    pub id: u64,
    pub cart_id: u64,
    pub product_id: u64,
    pub variant_id: u64,
    pub quantity: i32,
    /// The price shown when the item was added. Checkout always charges the current price.
    pub unit_price_snapshot: Decimal,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub cart: BelongsTo<Cart>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to(foreign_key = "variant_id")]
    pub variant: BelongsTo<ProductVariant>,
}
