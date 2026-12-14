//! Meta's WhatsApp Cloud API, as its reference documents it: a POST of JSON to
//! `graph.facebook.com/{version}/{phone_number_id}/messages` with the access token as a bearer
//! token, and webhooks signed with the app secret in `X-Hub-Signature-256`.

use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::Sha256;

use crate::config::services::WhatsApp;

const GRAPH: &str = "https://graph.facebook.com";

/// Meta's code for a free-form message sent more than 24 hours after the contact last wrote.
const OUTSIDE_SERVICE_WINDOW: i64 = 131047;

pub fn settings() -> WhatsApp {
    laravel::config().section::<WhatsApp>().clone()
}

pub enum SendOutcome {
    /// Meta took the message, under this id. Whether it arrives comes later, by webhook.
    Accepted(String),
    Rejected(String),
    /// No answer: the message may or may not have gone out.
    NoAnswer,
}

pub async fn send_text(
    phone_number_id: &str,
    access_token: &str,
    to: &str,
    body: &str,
) -> laravel::Result<SendOutcome> {
    let url = format!("{GRAPH}/{}/{phone_number_id}/messages", settings().graph_version);
    let request = client::post(url)
        .token(access_token)
        .accept_json()
        .timeout(20.seconds())
        .json(json!({
            "messaging_product": "whatsapp",
            "recipient_type": "individual",
            "to": format!("+{to}"),
            "type": "text",
            "text": { "preview_url": false, "body": body },
        }));

    let response = match request.await {
        Ok(response) => response,
        Err(client::Error::Connection(_)) => return Ok(SendOutcome::NoAnswer),
        Err(error) => return Err(error.into()),
    };
    let reply = response.json::<Value>().unwrap_or(Value::Null);

    if let Some(id) = reply["messages"][0]["id"]
        .as_str()
        .filter(|_| response.status().is_success())
    {
        return Ok(SendOutcome::Accepted(id.to_string()));
    }

    Ok(SendOutcome::Rejected(error_message(
        &reply["error"],
        response.status().as_u16(),
    )))
}

/// Largest file kept from a contact; anything bigger stays on the contact's phone.
pub const MAX_MEDIA_BYTES: u64 = 100 * 1024 * 1024;

pub enum MediaDownload {
    Downloaded {
        bytes: Vec<u8>,
        mime_type: Option<String>,
    },
    /// Meta didn't hand the file over this time; asking again later may work.
    Retry(String),
    /// The file can't be kept, however many times it is asked for.
    GiveUp(String),
}

/// Fetches a contact's file: Meta first answers where it is, behind a URL that lasts a few
/// minutes, and the file itself is then downloaded with the same token.
pub async fn download_media(
    phone_number_id: &str,
    access_token: &str,
    media_id: &str,
) -> laravel::Result<MediaDownload> {
    let url = format!("{GRAPH}/{}/{media_id}", settings().graph_version);
    let lookup = client::get(url)
        .token(access_token)
        .accept_json()
        .query([("phone_number_id", phone_number_id)])
        .timeout(20.seconds());

    let response = match lookup.await {
        Ok(response) => response,
        Err(client::Error::Connection(_)) => return Ok(MediaDownload::Retry("WhatsApp no respondió.".into())),
        Err(error) => return Err(error.into()),
    };
    let reply = response.json::<Value>().unwrap_or(Value::Null);
    let Some(file_url) = reply["url"].as_str().filter(|_| response.successful()) else {
        return Ok(MediaDownload::Retry(media_error(
            &reply["error"],
            response.status().as_u16(),
        )));
    };
    if reply["file_size"].as_u64().is_some_and(|size| size > MAX_MEDIA_BYTES) {
        return Ok(MediaDownload::GiveUp("El archivo pesa más de 100 MB.".into()));
    }
    let mime_type = reply["mime_type"].as_str().map(str::to_string);

    let file = match client::get(file_url).token(access_token).timeout(60.seconds()).await {
        Ok(file) => file,
        Err(client::Error::Connection(_)) => return Ok(MediaDownload::Retry("WhatsApp no respondió.".into())),
        Err(error) => return Err(error.into()),
    };
    if !file.successful() {
        return Ok(MediaDownload::Retry(format!(
            "WhatsApp respondió {} al descargar el archivo.",
            file.status().as_u16()
        )));
    }
    if file.bytes().len() as u64 > MAX_MEDIA_BYTES {
        return Ok(MediaDownload::GiveUp("El archivo pesa más de 100 MB.".into()));
    }

    Ok(MediaDownload::Downloaded {
        bytes: file.bytes().to_vec(),
        mime_type,
    })
}

fn media_error(error: &Value, status: u16) -> String {
    match error["error_data"]["details"].as_str().or(error["message"].as_str()) {
        Some(details) => format!("WhatsApp no entregó el archivo: {}", truncate(details, 250)),
        None => format!("WhatsApp respondió {status} al pedir el archivo."),
    }
}

/// A Graph API error in words a seller can act on.
fn error_message(error: &Value, status: u16) -> String {
    if error["code"].as_i64() == Some(OUTSIDE_SERVICE_WINDOW) {
        return "Pasaron más de 24 horas desde el último mensaje del cliente: WhatsApp solo permite plantillas aprobadas."
            .to_string();
    }

    let details = error["error_data"]["details"].as_str().or(error["message"].as_str());
    match details {
        Some(details) => format!("WhatsApp rechazó el mensaje: {}", truncate(details, 400)),
        None => format!("WhatsApp respondió {status} sin explicar el motivo."),
    }
}

/// The reason Meta gives in a `failed` status notification.
pub fn status_error(status: &Value) -> String {
    let error = &status["errors"][0];
    if error["code"].as_i64() == Some(OUTSIDE_SERVICE_WINDOW) {
        return error_message(error, 200);
    }

    let details = error["error_data"]["details"]
        .as_str()
        .or(error["message"].as_str())
        .or(error["title"].as_str())
        .unwrap_or("WhatsApp no pudo entregar el mensaje.");

    truncate(details, 480)
}

fn truncate(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Whether `signature` (`sha256=<hex>`) is the app secret's HMAC of the exact body Meta sent.
pub fn signature_is_valid(app_secret: &str, body: &[u8], signature: Option<&str>) -> bool {
    let Some(expected) = signature
        .and_then(|signature| signature.strip_prefix("sha256="))
        .and_then(|hex_digest| hex::decode(hex_digest).ok())
    else {
        return false;
    };

    let mut mac = Hmac::<Sha256>::new_from_slice(app_secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(body);
    mac.verify_slice(&expected).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(secret: &str, body: &[u8]) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(body);
        format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn only_the_app_secrets_signature_of_the_exact_body_passes() {
        let body = br#"{"object":"whatsapp_business_account"}"#;
        let signature = sign("secreto", body);

        assert!(signature_is_valid("secreto", body, Some(&signature)));
        assert!(!signature_is_valid("otro", body, Some(&signature)));
        assert!(!signature_is_valid("secreto", br#"{"object":"x"}"#, Some(&signature)));
        assert!(!signature_is_valid(
            "secreto",
            body,
            Some(signature.trim_start_matches("sha256="))
        ));
        assert!(!signature_is_valid("secreto", body, None));
    }

    #[test]
    fn the_closed_window_is_explained() {
        let error = json!({ "code": 131047, "message": "(#131047) Re-engagement message" });
        assert!(error_message(&error, 400).contains("24 horas"));
    }
}
