//! Culqi's notifications. They carry no signature, so a notification is only a hint: the charge
//! it names is fetched back from Culqi with the secret key, and only that answer moves an order.

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::Value;

use crate::models::{PaymentWebhookEvent, WebhookProcessing};
use crate::payments::{Settlement, culqi, settle};

const PROVIDER: &str = "culqi";

pub async fn store(Json(payload): Json<Value>) -> laravel::Result<StatusCode> {
    let event_id = payload["id"].as_str().map(str::to_string);

    let known = match &event_id {
        Some(event_id) => {
            PaymentWebhookEvent::query()
                .filter(
                    PaymentWebhookEvent::provider.eq(PROVIDER)
                        & PaymentWebhookEvent::provider_event_id.eq(event_id.as_str()),
                )
                .first()
                .await?
        }
        None => None,
    };

    let mut event = match known {
        // Delivered again: only an event that failed before is worth another try.
        Some(event) if event.processing_status != WebhookProcessing::Failed => return Ok(StatusCode::OK),
        Some(event) => event,
        None => {
            // A duplicate racing this one trips the unique index and gets retried by Culqi.
            create!(PaymentWebhookEvent {
                provider: PROVIDER,
                provider_event_id: event_id.as_deref(),
                event_type: payload["type"].as_str().unwrap_or("desconocido"),
                payload_json: payload.clone(),
                processing_status: WebhookProcessing::Received,
            })
            .await?
        }
    };

    let (status, note) = match process(&payload).await {
        Ok(outcome) => outcome,
        Err(error) => {
            tracing::error!(%error, event = event.id, "could not process a Culqi webhook");
            update!(event {
                processing_status: WebhookProcessing::Failed,
                processing_note: Some("Error al procesar; Culqi lo reintentará."),
            })
            .await?;
            // A failure status makes Culqi send the event again later.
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

async fn process(payload: &Value) -> laravel::Result<(WebhookProcessing, &'static str)> {
    let Some(charge_id) = culqi::charge_id_in(payload) else {
        return Ok((WebhookProcessing::Ignored, "El evento no menciona un cargo."));
    };
    if !culqi::is_enabled() {
        return Err(laravel::Error::msg("Culqi is not configured"));
    }
    let Some(charge) = culqi::find_successful_charge(&charge_id).await? else {
        return Ok((WebhookProcessing::Ignored, "Culqi no reporta ese cargo como exitoso."));
    };

    Ok(match settle(charge, None).await? {
        Settlement::Paid => (WebhookProcessing::Processed, "Pedido marcado como pagado."),
        Settlement::AlreadySettled => (WebhookProcessing::Processed, "El cargo ya estaba registrado."),
        Settlement::AmountMismatch => (WebhookProcessing::Processed, "Importe distinto al del pedido: revisar."),
        Settlement::UnknownOrder => (WebhookProcessing::Ignored, "El cargo no corresponde a un pedido."),
    })
}
