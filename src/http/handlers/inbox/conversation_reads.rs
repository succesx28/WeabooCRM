use laravel::model::update;
use laravel::prelude::*;

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::Conversation;

/// Marks the conversation's messages as seen by the store.
pub async fn store(tenancy: Tenancy, mut conversation: Conversation) -> laravel::Result<StatusCode> {
    ensure_visible(&tenancy, &conversation)?;

    if conversation.unread_count != 0 {
        update!(conversation { unread_count: 0 }).await?;
    }

    Ok(StatusCode::NO_CONTENT)
}
