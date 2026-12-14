use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::ensure_visible;
use crate::http::handlers::crm::{UserSummary, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::{Conversation, MediaStatus, MessageDirection, MessageStatus, WhatsappMessage};
use crate::whatsapp;

const PAGE_SIZE: u64 = 50;

#[laravel::query]
pub struct MessageWindow {
    /// Older messages than this one, to scroll back through the history.
    before_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewMessage {
    #[validate(required.message("Escribe un mensaje."), max_length(4096))]
    body: String,
}

#[derive(Serialize)]
pub struct MessageResource {
    id: u64,
    direction: MessageDirection,
    message_type: String,
    type_label: &'static str,
    body: Option<String>,
    delivery_status: MessageStatus,
    error_message: Option<String>,
    author: Option<UserSummary>,
    sent_at: Timestamp,
    media: Option<MediaResource>,
}

#[derive(Serialize)]
pub struct MediaResource {
    status: MediaStatus,
    mime_type: Option<String>,
    filename: Option<String>,
    /// Where the file is served once downloaded.
    url: Option<String>,
    error: Option<String>,
}

impl From<WhatsappMessage> for MessageResource {
    fn from(message: WhatsappMessage) -> Self {
        Self {
            author: message.author.as_ref().map(UserSummary::from),
            type_label: whatsapp::type_label(&message.message_type),
            sent_at: message.provider_timestamp.unwrap_or(message.created_at),
            media: message.media_status.map(|status| MediaResource {
                status,
                url: (status == MediaStatus::Ready)
                    .then(|| format!("/panel/api/whatsapp-messages/{}/media", message.id)),
                mime_type: message.media_mime_type.clone(),
                filename: message.media_filename.clone(),
                error: message.media_error.clone(),
            }),
            id: message.id,
            direction: message.direction,
            message_type: message.message_type,
            body: message.body,
            delivery_status: message.delivery_status,
            error_message: message.error_message,
        }
    }
}

#[derive(Serialize)]
pub struct MessagePage {
    /// Oldest first.
    data: Vec<MessageResource>,
    has_more: bool,
}

pub async fn index(
    tenancy: Tenancy,
    conversation: Conversation,
    Query(window): Query<MessageWindow>,
) -> laravel::Result<Json<MessagePage>> {
    ensure_visible(&tenancy, &conversation)?;

    let mut messages = WhatsappMessage::query()
        .with(WhatsappMessage::author)
        .filter(WhatsappMessage::conversation_id.eq(conversation.id))
        .order_by(WhatsappMessage::id.desc())
        .limit(PAGE_SIZE + 1);
    if let Some(before_id) = window.before_id {
        messages = messages.filter(WhatsappMessage::id.lt(before_id));
    }

    let mut messages = messages.get().await?;
    let has_more = messages.len() as u64 > PAGE_SIZE;
    messages.truncate(PAGE_SIZE as usize);
    messages.reverse();

    Ok(Json(MessagePage {
        data: messages.into_iter().map(MessageResource::from).collect(),
        has_more,
    }))
}

pub async fn store(
    tenancy: Tenancy,
    mut conversation: Conversation,
    Valid(input): Valid<NewMessage>,
) -> laravel::Result<(StatusCode, Json<MessageResource>)> {
    ensure_visible(&tenancy, &conversation)?;

    // A seller who answers a waiting conversation takes it.
    if conversation.assigned_user_id.is_none() && restricted_to(&tenancy).is_some() {
        update!(conversation {
            assigned_user_id: Some(tenancy.user.id)
        })
        .await?;
    }

    let message = whatsapp::reply(&mut conversation, tenancy.user.id, &input.body).await?;
    let message = WhatsappMessage::query()
        .with(WhatsappMessage::author)
        .find_or_fail(message.id)
        .await?;

    Ok((StatusCode::CREATED, Json(message.into())))
}
