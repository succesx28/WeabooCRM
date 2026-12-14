//! WhatsApp conversations: what Meta notifies becomes messages in the store's inbox, and what a
//! seller writes goes out through `cloud_api`. Nothing here ever answers a contact on its own.

pub mod cloud_api;

use laravel::crypt;
use laravel::db;
use laravel::model::{create, update};
use laravel::storage;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::Value;

use crate::models::{
    Conversation, ConversationStatus, Customer, MEDIA_ATTEMPTS, MediaStatus, MessageDirection, MessageStatus,
    WebhookProcessing, WhatsappAccount, WhatsappMessage,
};
use cloud_api::{MediaDownload, SendOutcome};

/// Message types that carry a file, under the key Meta puts it in.
const MEDIA_TYPES: [&str; 5] = ["image", "audio", "video", "document", "sticker"];

/// Applies one webhook notification. Safe to repeat: messages are known by Meta's id and
/// statuses only move forward.
pub async fn ingest(payload: &Value) -> laravel::Result<(WebhookProcessing, String)> {
    if payload["object"] != "whatsapp_business_account" {
        return Ok((
            WebhookProcessing::Ignored,
            "No es un aviso de WhatsApp Business.".into(),
        ));
    }

    let (mut received, mut tracked, mut unknown_numbers) = (0, 0, 0);
    for change in items(&payload["entry"])
        .iter()
        .flat_map(|entry| items(&entry["changes"]))
    {
        if change["field"] != "messages" {
            continue;
        }
        let value = &change["value"];
        let Some(phone_number_id) = value["metadata"]["phone_number_id"].as_str() else {
            continue;
        };
        let Some(account) = WhatsappAccount::query()
            .filter(WhatsappAccount::phone_number_id.eq(phone_number_id) & WhatsappAccount::is_active.eq(true))
            .first()
            .await?
        else {
            unknown_numbers += 1;
            continue;
        };

        for message in items(&value["messages"]) {
            received += usize::from(receive(&account, value, message).await?);
        }
        for status in items(&value["statuses"]) {
            tracked += usize::from(track(&account, status).await?);
        }
    }

    let note = format!("{received} mensajes nuevos, {tracked} estados actualizados.");
    if unknown_numbers > 0 && received + tracked == 0 {
        return Ok((
            WebhookProcessing::Ignored,
            "El número no está conectado a ninguna tienda.".into(),
        ));
    }

    Ok((WebhookProcessing::Processed, note))
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn timestamp(value: &Value) -> Option<Timestamp> {
    let seconds = value.as_str()?.parse::<i64>().ok()?;
    Timestamp::from_second(seconds).ok()
}

/// Stores a message from a contact. `false` when it was already stored.
async fn receive(account: &WhatsappAccount, value: &Value, message: &Value) -> laravel::Result<bool> {
    let (Some(id), Some(from)) = (message["id"].as_str(), message["from"].as_str()) else {
        return Ok(false);
    };
    if WhatsappMessage::query()
        .filter(WhatsappMessage::provider_message_id.eq(id))
        .first()
        .await?
        .is_some()
    {
        return Ok(false);
    }

    let contact_name = items(&value["contacts"])
        .iter()
        .find(|contact| contact["wa_id"] == from)
        .and_then(|contact| contact["profile"]["name"].as_str());
    let sent_at = timestamp(&message["timestamp"]).unwrap_or_else(|| laravel::now().timestamp());
    let message_type = message["type"].as_str().unwrap_or("unknown");
    let body = message_body(message, message_type);
    let preview = preview(message_type, body.as_deref());
    let media = MEDIA_TYPES
        .contains(&message_type)
        .then(|| &message[message_type])
        .filter(|media| media["id"].is_string());
    let text = |field: &str, max: usize| {
        media
            .and_then(|media| media[field].as_str())
            .map(|value| value.chars().take(max).collect::<String>())
    };
    let (media_id, media_mime_type, media_filename) = (text("id", 128), text("mime_type", 100), text("filename", 255));

    db::transaction(async |_| {
        let mut conversation = conversation_with(account, from, contact_name).await?;

        create!(WhatsappMessage {
            tenant_id: account.tenant_id,
            conversation_id: conversation.id,
            provider_message_id: Some(id),
            direction: MessageDirection::Inbound,
            message_type,
            body: body.as_deref(),
            delivery_status: MessageStatus::Received,
            provider_timestamp: Some(sent_at),
            media_status: media_id.as_ref().map(|_| MediaStatus::Pending),
            media_id: media_id.as_deref(),
            media_mime_type: media_mime_type.as_deref(),
            media_filename: media_filename.as_deref(),
        })
        .await?;

        let last_inbound_at = conversation.last_inbound_at.map_or(sent_at, |at| at.max(sent_at));
        let is_latest = conversation.last_message_at.is_none_or(|at| at <= sent_at);
        update!(conversation {
            status: ConversationStatus::Open,
            unread_count: conversation.unread_count + 1,
            last_inbound_at: Some(last_inbound_at),
            last_message_at: Some(if is_latest {
                sent_at
            } else {
                conversation.last_message_at.unwrap_or(sent_at)
            }),
            last_message_preview: if is_latest {
                Some(preview.clone())
            } else {
                conversation.last_message_preview.clone()
            },
        })
        .await?;

        Ok(true)
    })
    .await
}

/// The contact's conversation with the store, started the first time they write.
async fn conversation_with(
    account: &WhatsappAccount,
    wa_id: &str,
    contact_name: Option<&str>,
) -> laravel::Result<Conversation> {
    let known = Conversation::query()
        .filter(Conversation::whatsapp_account_id.eq(account.id) & Conversation::contact_wa_id.eq(wa_id))
        .lock_for_update()
        .first()
        .await?;

    match known {
        Some(mut conversation) => {
            if let Some(name) = contact_name.filter(|name| conversation.contact_name.as_deref() != Some(name)) {
                update!(conversation {
                    contact_name: Some(name)
                })
                .await?;
            }
            Ok(conversation)
        }
        None => {
            create!(Conversation {
                tenant_id: account.tenant_id,
                whatsapp_account_id: account.id,
                contact_wa_id: wa_id,
                contact_name,
                customer_id: matching_customer(account.tenant_id, wa_id).await?,
                status: ConversationStatus::Open,
            })
            .await
        }
    }
}

/// The store's customer with this WhatsApp number, when exactly one has it.
pub async fn matching_customer(tenant_id: u64, wa_id: &str) -> laravel::Result<Option<u64>> {
    let mut numbers = vec![wa_id.to_string()];
    if let Some(local) = wa_id.strip_prefix("51").filter(|local| local.len() == 9) {
        numbers.push(local.to_string());
    }

    let customers = Customer::query()
        .filter(
            Customer::tenant_id.eq(tenant_id)
                & (db::raw!("regexp_replace(coalesce(whatsapp_phone, ''), '[^0-9]', '') in ({...numbers})")
                    | db::raw!("regexp_replace(coalesce(phone, ''), '[^0-9]', '') in ({...numbers})")),
        )
        .limit(2)
        .get()
        .await?;

    Ok(match customers.as_slice() {
        [customer] => Some(customer.id),
        _ => None,
    })
}

/// The text of a message: its body, or the caption of a photo, video or document. Media itself
/// isn't downloaded yet.
fn message_body(message: &Value, message_type: &str) -> Option<String> {
    let text = match message_type {
        "text" => message["text"]["body"].as_str(),
        "image" | "video" | "document" => message[message_type]["caption"].as_str(),
        _ => None,
    };

    text.map(|text| text.chars().take(4096).collect())
}

pub fn type_label(message_type: &str) -> &'static str {
    match message_type {
        "text" => "Mensaje",
        "image" => "Foto",
        "video" => "Video",
        "audio" => "Audio",
        "document" => "Documento",
        "sticker" => "Sticker",
        "location" => "Ubicación",
        "contacts" => "Contacto",
        "reaction" => "Reacción",
        _ => "Mensaje no compatible",
    }
}

fn preview(message_type: &str, body: Option<&str>) -> String {
    let text = match (message_type, body) {
        ("text", Some(body)) => body.to_string(),
        (_, Some(caption)) => format!("[{}] {caption}", type_label(message_type)),
        (_, None) => format!("[{}]", type_label(message_type)),
    };

    text.chars().take(200).collect()
}

/// Applies a delivery status Meta reported for one of the store's messages.
async fn track(account: &WhatsappAccount, status: &Value) -> laravel::Result<bool> {
    let (Some(id), Some(next)) = (
        status["id"].as_str(),
        status["status"].as_str().and_then(MessageStatus::from_meta),
    ) else {
        return Ok(false);
    };

    db::transaction(async |_| {
        let Some(mut message) = WhatsappMessage::query()
            .filter(WhatsappMessage::provider_message_id.eq(id) & WhatsappMessage::tenant_id.eq(account.tenant_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };
        if !message.delivery_status.advances_to(next) {
            return Ok(false);
        }

        let error_message = (next == MessageStatus::Failed).then(|| cloud_api::status_error(status));
        update!(message {
            delivery_status: next,
            error_message,
        })
        .await?;

        Ok(true)
    })
    .await
}

/// Sends a seller's text to the contact. A refusal from Meta is kept as a failed message, so the
/// seller sees what didn't go out.
pub async fn reply(conversation: &mut Conversation, author_id: u64, body: &str) -> laravel::Result<WhatsappMessage> {
    let account = WhatsappAccount::find_or_fail(conversation.whatsapp_account_id).await?;
    if !account.is_active {
        invalid!(body => "El número de WhatsApp de la tienda está desactivado.");
    }
    if !conversation.can_reply() {
        invalid!(body => "Pasaron más de 24 horas desde el último mensaje del cliente: WhatsApp solo permite plantillas aprobadas, que aún no están disponibles.");
    }

    let token = crypt::decrypt_string(&account.access_token)?;
    let outcome = cloud_api::send_text(&account.phone_number_id, &token, &conversation.contact_wa_id, body).await?;
    let (provider_message_id, delivery_status, error_message) = match outcome {
        SendOutcome::Accepted(id) => (Some(id), MessageStatus::Accepted, None),
        SendOutcome::Rejected(message) => (None, MessageStatus::Failed, Some(message)),
        SendOutcome::NoAnswer => (
            None,
            MessageStatus::Failed,
            Some("WhatsApp no respondió a tiempo. Revisa en el teléfono si llegó antes de reenviarlo.".to_string()),
        ),
    };

    let now = laravel::now().timestamp();
    let message = create!(WhatsappMessage {
        tenant_id: conversation.tenant_id,
        conversation_id: conversation.id,
        provider_message_id,
        direction: MessageDirection::Outbound,
        message_type: "text",
        body: Some(body),
        delivery_status,
        error_message,
        author_user_id: Some(author_id),
        provider_timestamp: Some(now),
    })
    .await?;

    update!(conversation {
        status: if conversation.status == ConversationStatus::Closed {
            ConversationStatus::Open
        } else {
            conversation.status
        },
        unread_count: 0,
        last_message_at: Some(now),
        last_message_preview: Some(body.chars().take(200).collect::<String>()),
    })
    .await?;

    Ok(message)
}

/// Fetches the files of recent media messages, oldest first. Each is tried a few times; Meta only
/// keeps them for a few days, so a file still missing after that is given up on.
pub async fn download_pending_media(limit: u64) -> laravel::Result<usize> {
    let pending = WhatsappMessage::query()
        .filter(
            WhatsappMessage::media_status.eq(MediaStatus::Pending) & WhatsappMessage::media_attempts.lt(MEDIA_ATTEMPTS),
        )
        .order_by(WhatsappMessage::id.asc())
        .limit(limit)
        .get()
        .await?;

    let mut downloaded = 0;
    for message in pending {
        downloaded += usize::from(download_media(message).await?);
    }

    Ok(downloaded)
}

async fn download_media(mut message: WhatsappMessage) -> laravel::Result<bool> {
    let Some(media_id) = message.media_id.clone() else {
        return Ok(false);
    };
    let conversation = Conversation::find_or_fail(message.conversation_id).await?;
    let account = WhatsappAccount::find_or_fail(conversation.whatsapp_account_id).await?;
    let attempts = message.media_attempts + 1;
    if !account.is_active {
        update!(message {
            media_attempts: attempts,
            media_status: give_up_after(attempts),
            media_error: Some("El número de WhatsApp de la tienda está desactivado.".to_string()),
        })
        .await?;
        return Ok(false);
    }

    let token = crypt::decrypt_string(&account.access_token)?;
    match cloud_api::download_media(&account.phone_number_id, &token, &media_id).await? {
        MediaDownload::Downloaded { bytes, mime_type } => {
            let mime_type = message.media_mime_type.clone().or(mime_type);
            let path = format!(
                "whatsapp/{}/{}/{}{}",
                message.tenant_id,
                message.conversation_id,
                message.id,
                extension(mime_type.as_deref())
            );
            storage::put(&path, bytes).await?;
            update!(message {
                media_attempts: attempts,
                media_status: Some(MediaStatus::Ready),
                media_path: Some(path),
                media_mime_type: mime_type,
                media_error: None::<String>,
            })
            .await?;
            Ok(true)
        }
        MediaDownload::Retry(reason) => {
            update!(message {
                media_attempts: attempts,
                media_status: give_up_after(attempts),
                media_error: Some(reason),
            })
            .await?;
            Ok(false)
        }
        MediaDownload::GiveUp(reason) => {
            update!(message {
                media_attempts: attempts,
                media_status: Some(MediaStatus::Failed),
                media_error: Some(reason),
            })
            .await?;
            Ok(false)
        }
    }
}

fn give_up_after(attempts: i32) -> Option<MediaStatus> {
    Some(if attempts >= MEDIA_ATTEMPTS {
        MediaStatus::Failed
    } else {
        MediaStatus::Pending
    })
}

/// A file extension for the stored copy, so it opens with the right program once downloaded.
fn extension(mime_type: Option<&str>) -> &'static str {
    let essence = mime_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim();
    match essence {
        "image/jpeg" => ".jpg",
        "image/png" => ".png",
        "image/webp" => ".webp",
        "audio/ogg" => ".ogg",
        "audio/mpeg" => ".mp3",
        "audio/mp4" => ".m4a",
        "audio/aac" => ".aac",
        "audio/amr" => ".amr",
        "video/mp4" => ".mp4",
        "video/3gpp" => ".3gp",
        "application/pdf" => ".pdf",
        "text/plain" => ".txt",
        "application/msword" => ".doc",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => ".docx",
        "application/vnd.ms-excel" => ".xls",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => ".xlsx",
        "application/vnd.ms-powerpoint" => ".ppt",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => ".pptx",
        _ => "",
    }
}
