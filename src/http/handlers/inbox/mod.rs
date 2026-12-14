//! The WhatsApp inbox. Whoever works the CRM answers conversations: a seller sees the ones given to
//! them and the unassigned ones waiting for someone; whoever manages the CRM sees all of them and
//! decides who answers what.

pub mod conversation_customers;
pub mod conversation_messages;
pub mod conversation_reads;
pub mod conversations;
pub mod inbox_pages;
pub mod message_media;
pub mod unread_conversations;
pub mod whatsapp_settings;

use laravel::time::Timestamp;
use serde::Serialize;

use super::crm::{UserSummary, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::{Conversation, ConversationStatus, Permission};

/// Answers 404 for a conversation of another tenant, or one a seller can't see.
pub fn ensure_visible(tenancy: &Tenancy, conversation: &Conversation) -> laravel::Result<()> {
    tenancy.ensure_owns(conversation.tenant_id)?;
    tenancy.authorize(Permission::ViewCrm)?;

    match restricted_to(tenancy) {
        Some(user_id)
            if conversation
                .assigned_user_id
                .is_some_and(|assigned| assigned != user_id) =>
        {
            Err(laravel::abort(404))
        }
        _ => Ok(()),
    }
}

#[derive(Serialize)]
pub struct LinkSummary {
    id: u64,
    label: String,
}

#[derive(Serialize)]
pub struct ConversationResource {
    id: u64,
    contact_name: Option<String>,
    contact_wa_id: String,
    status: ConversationStatus,
    assignee: Option<UserSummary>,
    customer: Option<LinkSummary>,
    order: Option<LinkSummary>,
    opportunity: Option<LinkSummary>,
    unread_count: i32,
    last_message_preview: Option<String>,
    last_message_at: Option<Timestamp>,
    can_reply: bool,
    reply_window_ends_at: Option<Timestamp>,
}

impl From<Conversation> for ConversationResource {
    fn from(conversation: Conversation) -> Self {
        Self {
            can_reply: conversation.can_reply(),
            reply_window_ends_at: conversation.reply_window_ends_at(),
            assignee: conversation.assignee.as_ref().map(UserSummary::from),
            customer: conversation.customer.as_ref().map(|customer| LinkSummary {
                id: customer.id,
                label: customer.display_name(),
            }),
            order: conversation.order.as_ref().map(|order| LinkSummary {
                id: order.id,
                label: order.order_number.clone(),
            }),
            opportunity: conversation.opportunity.as_ref().map(|opportunity| LinkSummary {
                id: opportunity.id,
                label: opportunity.title.clone(),
            }),
            id: conversation.id,
            contact_name: conversation.contact_name,
            contact_wa_id: conversation.contact_wa_id,
            status: conversation.status,
            unread_count: conversation.unread_count,
            last_message_preview: conversation.last_message_preview,
            last_message_at: conversation.last_message_at,
        }
    }
}

pub async fn load(id: u64) -> laravel::Result<Conversation> {
    Conversation::query()
        .with(Conversation::assignee)
        .with(Conversation::customer)
        .with(Conversation::order)
        .with(Conversation::opportunity)
        .find_or_fail(id)
        .await
}
