//! The audit trail: who did what to which record, kept per tenant.

use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::User;

/// The context key where the request's client address waits for the audit trail.
pub const CLIENT_IP: &str = "client_ip";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    OrderStatusChanged,
    OrderPaid,
    DocumentIssued,
    DocumentVoided,
    MemberCreated,
    MemberRoleChanged,
    MemberActivationChanged,
    StockAdjusted,
    Reassigned,
    CompanySettingsChanged,
    ProviderSettingsChanged,
    WhatsappSettingsChanged,
    DeliveryScheduled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AuditEntity {
    Order,
    SalesDocument,
    Membership,
    ProductVariant,
    Task,
    Lead,
    Customer,
    Opportunity,
    CompanySettings,
    Conversation,
    WhatsappAccount,
}

#[model]
pub struct AuditLog {
    pub id: u64,
    pub tenant_id: u64,
    pub user_id: Option<u64>,
    pub action: AuditAction,
    pub entity_type: AuditEntity,
    pub entity_id: u64,
    pub metadata_json: Option<Value>,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "user_id")]
    pub author: BelongsTo<Option<User>>,
}

impl AuditLog {
    /// Writes one line of the trail. The client address comes from the request being served, so
    /// work done by the provider or the scheduler is logged without one.
    pub async fn record(
        tenant_id: u64,
        user_id: Option<u64>,
        action: AuditAction,
        entity: (AuditEntity, u64),
        metadata: Value,
    ) -> laravel::Result<()> {
        create!(AuditLog {
            tenant_id,
            user_id,
            action,
            entity_type: entity.0,
            entity_id: entity.1,
            metadata_json: Some(metadata),
            ip_address: laravel::context::get_hidden::<String>(CLIENT_IP),
        })
        .await?;

        Ok(())
    }
}
