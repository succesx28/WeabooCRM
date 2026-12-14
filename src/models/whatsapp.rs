//! WhatsApp conversations through Meta's Cloud API: each store connects its own number, and every
//! contact who writes to it gets one conversation with the whole message history.

use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{Customer, Opportunity, Order, Tenant, User, WebhookProcessing};

/// How long after the contact's last message the store may answer freely; past it Meta only
/// accepts approved templates.
pub const SERVICE_WINDOW_HOURS: i64 = 24;

#[model]
pub struct WhatsappAccount {
    pub id: u64,
    pub tenant_id: u64,
    pub phone_number_id: String,
    pub business_account_id: Option<String>,
    pub display_phone_number: Option<String>,
    /// Encrypted with the application key; never serialized.
    pub access_token: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ConversationStatus {
    Open,
    Pending,
    Closed,
}

#[model]
pub struct Conversation {
    pub id: u64,
    pub tenant_id: u64,
    pub whatsapp_account_id: u64,
    /// The contact's WhatsApp number, digits only with the country code (`51987654321`).
    pub contact_wa_id: String,
    pub contact_name: Option<String>,
    pub customer_id: Option<u64>,
    pub order_id: Option<u64>,
    pub opportunity_id: Option<u64>,
    pub status: ConversationStatus,
    pub assigned_user_id: Option<u64>,
    #[default]
    pub unread_count: i32,
    pub last_message_preview: Option<String>,
    pub last_message_at: Option<Timestamp>,
    pub last_inbound_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
    #[belongs_to]
    pub opportunity: BelongsTo<Option<Opportunity>>,
    #[belongs_to(foreign_key = "assigned_user_id")]
    pub assignee: BelongsTo<Option<User>>,
}

impl Conversation {
    /// Whether a free-form message may still be sent: the contact wrote in the last 24 hours.
    pub fn can_reply(&self) -> bool {
        self.last_inbound_at
            .is_some_and(|at| at + SERVICE_WINDOW_HOURS.hours() > laravel::now().timestamp())
    }

    pub fn reply_window_ends_at(&self) -> Option<Timestamp> {
        self.last_inbound_at.map(|at| at + SERVICE_WINDOW_HOURS.hours())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageDirection {
    Inbound,
    Outbound,
}

/// Where a message stands. Outbound ones only move forward: Meta's notifications may arrive late
/// or out of order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    Received,
    /// Meta took the message; it hasn't reported it sent yet.
    Accepted,
    Sent,
    Delivered,
    Read,
    Failed,
}

impl MessageStatus {
    /// The status Meta reports in a notification (`played` is a voice message heard).
    pub fn from_meta(status: &str) -> Option<Self> {
        match status {
            "sent" => Some(Self::Sent),
            "delivered" => Some(Self::Delivered),
            "read" | "played" => Some(Self::Read),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }

    fn progress(self) -> u8 {
        match self {
            Self::Received | Self::Accepted => 0,
            Self::Sent => 1,
            Self::Failed => 2,
            Self::Delivered => 3,
            Self::Read => 4,
        }
    }

    /// Whether a notification of `next` should replace this status. A late `sent` never hides a
    /// failure, and a failure never undoes a delivery.
    pub fn advances_to(self, next: Self) -> bool {
        self != Self::Failed && next.progress() > self.progress()
    }
}

/// Where the file of a media message stands: Meta keeps it for a few days only, so it is fetched
/// right after the message arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MediaStatus {
    Pending,
    Ready,
    Failed,
}

/// Downloads tried before a file is given up on.
pub const MEDIA_ATTEMPTS: i32 = 5;

#[model]
pub struct WhatsappMessage {
    pub id: u64,
    pub tenant_id: u64,
    pub conversation_id: u64,
    pub provider_message_id: Option<String>,
    pub direction: MessageDirection,
    /// Meta's message type: `text`, `image`, `audio`, …
    pub message_type: String,
    pub body: Option<String>,
    pub delivery_status: MessageStatus,
    pub error_message: Option<String>,
    pub author_user_id: Option<u64>,
    pub provider_timestamp: Option<Timestamp>,
    pub media_id: Option<String>,
    pub media_mime_type: Option<String>,
    pub media_filename: Option<String>,
    pub media_status: Option<MediaStatus>,
    pub media_path: Option<String>,
    #[default]
    pub media_attempts: i32,
    pub media_error: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub conversation: BelongsTo<Conversation>,
    #[belongs_to(foreign_key = "author_user_id")]
    pub author: BelongsTo<Option<User>>,
}

/// A notification from Meta, stored before it's processed so a retry is recognized.
#[model]
pub struct WhatsappWebhookEvent {
    pub id: u64,
    pub payload_hash: String,
    pub payload_json: serde_json::Value,
    pub processing_status: WebhookProcessing,
    pub processing_note: Option<String>,
    pub processed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A phone as WhatsApp identifies it: digits only, with Peru's code added to a bare 9-digit
/// mobile number. `None` when it can't be a phone.
pub fn wa_id_for(phone: &str) -> Option<String> {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.strip_prefix("00").unwrap_or(&digits);

    match digits.len() {
        9 if digits.starts_with('9') => Some(format!("51{digits}")),
        8..=15 => Some(digits.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peruvian_mobiles_get_their_country_code() {
        assert_eq!(wa_id_for("987 654 321").as_deref(), Some("51987654321"));
        assert_eq!(wa_id_for("+51 987-654-321").as_deref(), Some("51987654321"));
        assert_eq!(wa_id_for("0051987654321").as_deref(), Some("51987654321"));
        assert_eq!(wa_id_for("123"), None);
    }

    #[test]
    fn statuses_only_move_forward() {
        use MessageStatus::*;

        assert!(Accepted.advances_to(Sent));
        assert!(Sent.advances_to(Read));
        assert!(!Read.advances_to(Delivered));
        assert!(!Failed.advances_to(Sent));
        assert!(Sent.advances_to(Failed));
        assert!(!Delivered.advances_to(Failed));
    }
}
