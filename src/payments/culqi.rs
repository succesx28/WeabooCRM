//! Culqi's REST API, as the official SDKs call it: `https://api.culqi.com/v2`, with the secret key
//! as a bearer token. The rest of the application sees only the types in `crate::payments`.

use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{ChargeOutcome, ConfirmedCharge};
use crate::config::services::Culqi;
use crate::models::Order;

const API: &str = "https://api.culqi.com/v2";

/// Fields of a charge that describe the card or the buyer, dropped before anything is stored.
const PRIVATE_FIELDS: [&str; 3] = ["source", "antifraud_details", "client"];

fn settings() -> Culqi {
    laravel::config().section::<Culqi>().clone()
}

/// The keys to use, when payments are configured and allowed in this environment.
fn keys() -> Option<(String, String)> {
    let culqi = settings();
    let public_key = culqi.public_key.filter(|key| !key.is_empty())?;
    let secret_key = culqi.secret_key.filter(|key| !key.is_empty())?;
    let is_test = public_key.starts_with("pk_test_") && secret_key.starts_with("sk_test_");

    (is_test || culqi.live_enabled).then_some((public_key, secret_key))
}

pub fn is_enabled() -> bool {
    keys().is_some()
}

/// The key the browser's checkout uses to turn a card or Yape code into a token.
pub fn public_key() -> Option<String> {
    keys().map(|(public_key, _)| public_key)
}

fn secret_key() -> laravel::Result<String> {
    keys()
        .map(|(_, secret_key)| secret_key)
        .ok_or_else(|| laravel::Error::msg("Culqi is not configured"))
}

/// Charges the order's total, as stored on the server, to a card or Yape token.
pub async fn charge(order: &Order, token_id: &str) -> laravel::Result<ChargeOutcome> {
    let request = client::post(format!("{API}/charges"))
        .token(secret_key()?)
        .accept_json()
        .timeout(30.seconds())
        .json(json!({
            "amount": order.amount_in_cents().to_string(),
            "currency_code": "PEN",
            "email": order.contact_email,
            "source_id": token_id,
            "description": format!("Pedido {}", order.order_number),
            "metadata": {
                "order_id": order.id.to_string(),
                "order_number": order.order_number,
                "tenant_id": order.tenant_id.to_string(),
            },
        }));

    let response = match request.await {
        Ok(response) => response,
        // No answer: the charge may or may not exist. The webhook settles it.
        Err(client::Error::Connection(_)) => return Ok(ChargeOutcome::Unconfirmed),
        Err(error) => return Err(error.into()),
    };

    let body: Value = response.json().unwrap_or(Value::Null);

    // Culqi's 3DS flow: 201 is a successful charge, 200 asks for bank authentication, and any
    // 4xx or 5xx is a failed charge.
    Ok(match response.status().as_u16() {
        201 => match confirmed_charge(&body) {
            Some(charge) => ChargeOutcome::Paid(charge),
            None => ChargeOutcome::Unconfirmed,
        },
        200 => ChargeOutcome::NeedsAuthentication {
            raw: Some(sanitized(&body)),
        },
        _ => ChargeOutcome::Declined {
            message: body["user_message"]
                .as_str()
                .unwrap_or("El pago fue rechazado. Prueba con otra tarjeta o con Yape.")
                .to_string(),
            raw: Some(sanitized(&body)),
        },
    })
}

/// The charge as Culqi reports it, when it exists and succeeded. Webhook payloads aren't signed,
/// so this answer, fetched with the secret key, is what decides a payment.
pub async fn find_successful_charge(charge_id: &str) -> laravel::Result<Option<ConfirmedCharge>> {
    let response = client::get(format!("{API}/charges/{charge_id}"))
        .token(secret_key()?)
        .accept_json()
        .timeout(30.seconds())
        .await?;

    if response.status() == 404 {
        return Ok(None);
    }

    let body: Value = response.ensure_successful()?.json()?;
    let succeeded = body["response_code"] == "venta_exitosa" || body["state"] == "Exitosa";

    Ok(succeeded.then(|| confirmed_charge(&body)).flatten())
}

fn confirmed_charge(body: &Value) -> Option<ConfirmedCharge> {
    let id = body["id"].as_str().filter(|id| id.starts_with("chr_"))?;

    Some(ConfirmedCharge {
        id: id.to_string(),
        amount_in_cents: integer(&body["amount"])?,
        currency: body["currency_code"]
            .as_str()
            .or(body["currency"].as_str())
            .unwrap_or_default()
            .to_string(),
        order_id: integer(&body["metadata"]["order_id"]).and_then(|id| u64::try_from(id).ok()),
        raw: sanitized(body),
    })
}

/// A number Culqi may send as JSON number or as text.
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

fn sanitized(body: &Value) -> Value {
    let mut body = body.clone();
    if let Some(fields) = body.as_object_mut() {
        for field in PRIVATE_FIELDS {
            fields.remove(field);
        }
    }

    body
}

/// The charge a webhook talks about, wherever the payload puts it: Culqi documents the event
/// categories but not their envelope, and `data` may arrive as an object or as JSON text.
pub fn charge_id_in(payload: &Value) -> Option<String> {
    let data = match &payload["data"] {
        Value::String(text) => serde_json::from_str(text).unwrap_or(Value::Null),
        data => data.clone(),
    };

    [&data["id"], &data["object"]["id"], &payload["id"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|id| id.starts_with("chr_"))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_charge_in_any_envelope() {
        let as_text = json!({ "id": "evt_1", "type": "charge.creation.succeeded", "data": "{\"id\":\"chr_test_1\"}" });
        let as_object = json!({ "data": { "object": { "id": "chr_test_2" } } });
        let order = json!({ "data": { "id": "ord_test_3" } });

        assert_eq!(charge_id_in(&as_text).as_deref(), Some("chr_test_1"));
        assert_eq!(charge_id_in(&as_object).as_deref(), Some("chr_test_2"));
        assert_eq!(charge_id_in(&order), None);
    }

    #[test]
    fn drops_card_and_buyer_details() {
        let body = json!({ "id": "chr_test_1", "amount": "1000", "source": { "card_number": "411111******1111" } });

        let charge = confirmed_charge(&body).unwrap();
        assert_eq!(charge.amount_in_cents, 1000);
        assert!(charge.raw.get("source").is_none());
    }
}
