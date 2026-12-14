//! The file of a photo, audio, video or document a contact sent, served only to whoever can see the
//! conversation.

use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Conversation, WhatsappMessage};

pub async fn show(tenancy: Tenancy, whatsapp_message: WhatsappMessage) -> laravel::Result<FileResponse> {
    tenancy.ensure_owns(whatsapp_message.tenant_id)?;
    let conversation = Conversation::find_or_fail(whatsapp_message.conversation_id).await?;
    ensure_visible(&tenancy, &conversation)?;

    let path = whatsapp_message.media_path.as_deref().or_abort(404)?;
    let response = storage::response(path)?;

    Ok(match whatsapp_message.media_filename {
        Some(filename) => response.name(filename),
        None => response,
    })
}
