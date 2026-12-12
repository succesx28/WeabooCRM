use laravel::model::{BelongsTo, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Order, PaymentStatus};

/// One attempt to collect an order's total through a provider. The raw response keeps no card data.
#[model]
pub struct Payment {
    pub id: u64,
    pub tenant_id: u64,
    pub order_id: u64,
    pub provider: String,
    pub provider_payment_id: Option<String>,
    pub provider_order_id: Option<String>,
    pub payment_method: String,
    pub amount: Decimal,
    pub currency: String,
    pub status: PaymentStatus,
    pub failure_message: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub raw_response_json: Option<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WebhookProcessing {
    Received,
    Processed,
    Ignored,
    Failed,
}

/// A notification from a payment provider, stored before it's acted on so a repeat is recognized.
#[model(table = "payment_webhook_events")]
pub struct PaymentWebhookEvent {
    pub id: u64,
    pub provider: String,
    pub provider_event_id: Option<String>,
    pub event_type: String,
    pub payload_json: serde_json::Value,
    pub processing_status: WebhookProcessing,
    pub processing_note: Option<String>,
    pub processed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
