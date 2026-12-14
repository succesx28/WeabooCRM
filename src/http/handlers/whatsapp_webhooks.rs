//! Meta's webhook for every store's WhatsApp number: a GET to verify the subscription and signed
//! POSTs with messages and delivery statuses.

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::models::{WebhookProcessing, WhatsappWebhookEvent};
use crate::whatsapp::{self, cloud_api};

/// Echoes Meta's challenge when it presents the verify token configured for the app.
pub async fn show(request: Request) -> laravel::Result<String> {
    // Meta's parameter names have dots (`hub.mode`), which typed query input doesn't take.
    let url = request.full_url();
    let query = url.split_once('?').map_or("", |(_, query)| query);
    let param = |name: &str| {
        form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };

    let configured = cloud_api::settings().verify_token.filter(|token| !token.is_empty());
    let matches = configured.is_some_and(|token| param("hub.verify_token").as_deref() == Some(token.as_str()));
    if param("hub.mode").as_deref() != Some("subscribe") || !matches {
        return Err(laravel::abort(403));
    }

    param("hub.challenge").or_abort(400)
}

pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let Some(app_secret) = cloud_api::settings().app_secret.filter(|secret| !secret.is_empty()) else {
        // Not connected yet: nothing can be trusted, and Meta keeps retrying until it is.
        return Ok(StatusCode::SERVICE_UNAVAILABLE);
    };
    let body = request.content().or_abort(400)?;
    if !cloud_api::signature_is_valid(&app_secret, body, request.header("x-hub-signature-256")) {
        return Err(laravel::abort(401));
    }
    let Ok(payload) = serde_json::from_slice::<Value>(body) else {
        return Err(laravel::abort(400));
    };

    let payload_hash = hex::encode(Sha256::digest(body));
    let known = WhatsappWebhookEvent::query()
        .filter(WhatsappWebhookEvent::payload_hash.eq(&payload_hash))
        .first()
        .await?;
    let mut event = match known {
        // Delivered again: only one that failed before is worth another try.
        Some(event) if event.processing_status != WebhookProcessing::Failed => return Ok(StatusCode::OK),
        Some(event) => event,
        None => {
            create!(WhatsappWebhookEvent {
                payload_hash: &payload_hash,
                payload_json: payload.clone(),
                processing_status: WebhookProcessing::Received,
            })
            .await?
        }
    };

    let (status, note) = match whatsapp::ingest(&payload).await {
        Ok(outcome) => outcome,
        Err(error) => {
            tracing::error!(%error, event = event.id, "could not process a WhatsApp webhook");
            update!(event {
                processing_status: WebhookProcessing::Failed,
                processing_note: Some("Error al procesar; Meta lo reintentará."),
            })
            .await?;
            return Ok(StatusCode::SERVICE_UNAVAILABLE);
        }
    };

    update!(event {
        processing_status: status,
        processing_note: Some(note),
        processed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(StatusCode::OK)
}
