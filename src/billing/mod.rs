//! Sending receipts, invoices and remission guides to SUNAT through Nubefact. The rest of the
//! application calls `submit` and `refresh`; only `nubefact` knows the provider's format.

pub mod nubefact;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::crypt;
use laravel::model::update;
use laravel::storage;
use laravel::time::ToSpan;
use serde_json::Value;

use crate::config::services::Nubefact;
use crate::models::{CompanySettings, SalesDocument, SunatStatus, VoidStatus};
use nubefact::{Credentials, Reply};

pub const PROVIDER: &str = "nubefact";

/// Why `url` can't be the store's RUTA, if it can't. Outside production only Nubefact's demo
/// environment is accepted.
pub fn url_error(url: &str) -> Option<&'static str> {
    let Some(rest) = url.strip_prefix("https://") else {
        return Some("La RUTA debe empezar con https://.");
    };
    let host = rest.split('/').next().unwrap_or_default();

    if host != "nubefact.com" && !host.ends_with(".nubefact.com") {
        return Some("La RUTA debe ser una dirección de nubefact.com.");
    }
    if host != "demo.nubefact.com" && !production_enabled() {
        return Some("Por ahora solo se acepta la RUTA de demostración (demo.nubefact.com).");
    }

    None
}

pub fn production_enabled() -> bool {
    laravel::config().section::<Nubefact>().production_enabled
}

/// The store's RUTA and TOKEN, when it set both and the RUTA is still allowed.
pub async fn credentials(tenant_id: u64) -> laravel::Result<Option<Credentials>> {
    let Some(settings) = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenant_id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let (Some(url), Some(token)) = (settings.provider_url, settings.provider_token) else {
        return Ok(None);
    };
    if url_error(&url).is_some() {
        return Ok(None);
    }

    Ok(Some(Credentials {
        url,
        token: crypt::decrypt_string(&token)?,
    }))
}

/// Sends the document to Nubefact and records the answer.
pub async fn submit(document_id: u64) -> laravel::Result<SalesDocument> {
    let mut document = SalesDocument::find_or_fail(document_id).await?;
    let Some(credentials) = credentials(document.tenant_id).await? else {
        record_problem(
            &mut document,
            "Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.",
        )
        .await?;
        return Ok(document);
    };

    let reply = nubefact::send(&credentials, &nubefact::generate_payload(&document)).await?;
    update!(document {
        submitted_at: Some(laravel::now().timestamp()),
    })
    .await?;
    apply(&mut document, reply).await?;

    Ok(document)
}

/// Asks Nubefact how the document stands. One Nubefact never received is sent again with the same
/// series and number, so retrying can never create a second document.
pub async fn refresh(document_id: u64) -> laravel::Result<SalesDocument> {
    let mut document = SalesDocument::find_or_fail(document_id).await?;
    if document.submitted_at.is_none() {
        return submit(document.id).await;
    }
    let Some(credentials) = credentials(document.tenant_id).await? else {
        record_problem(
            &mut document,
            "Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.",
        )
        .await?;
        return Ok(document);
    };

    match nubefact::send(&credentials, &nubefact::query_payload(&document)).await? {
        Reply::Answered(body) if body.get("errors").is_none_or(Value::is_null) => {
            apply(&mut document, Reply::Answered(body)).await?;
            Ok(document)
        }
        // Not found there, or the query itself failed: send the document again.
        Reply::Answered(_) => submit(document.id).await,
        Reply::NoAnswer => {
            apply(&mut document, Reply::NoAnswer).await?;
            Ok(document)
        }
    }
}

/// Checks documents and low notices still waiting on Nubefact, oldest first. Returns how many it
/// checked.
pub async fn refresh_pending() -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let pending = SalesDocument::query()
        .filter(
            SalesDocument::sunat_status.eq(SunatStatus::PendingSubmission)
                & SalesDocument::voided_at.is_null()
                & SalesDocument::created_at.lt(now - 2.minutes())
                & SalesDocument::created_at.gt(now - (7 * 24).hours()),
        )
        .order_by(SalesDocument::id)
        .limit(50)
        .get()
        .await?;

    for document in &pending {
        if let Err(error) = refresh(document.id).await {
            tracing::warn!(document_id = document.id, %error, "could not refresh a sales document");
        }
    }

    let voids = SalesDocument::query()
        .filter(
            SalesDocument::void_status.eq(VoidStatus::Pending)
                & SalesDocument::void_requested_at.lt(now - 2.minutes())
                & SalesDocument::void_requested_at.gt(now - (7 * 24).hours()),
        )
        .order_by(SalesDocument::id)
        .limit(50)
        .get()
        .await?;

    for document in &voids {
        if let Err(error) = refresh_void(document.id).await {
            tracing::warn!(document_id = document.id, %error, "could not refresh a low notice");
        }
    }

    Ok(pending.len() + voids.len())
}

async fn record_problem(document: &mut SalesDocument, message: &str) -> laravel::Result<()> {
    update!(document {
        provider_message: Some(message.to_string()),
    })
    .await
}

/// Records Nubefact's answer. A document counts as accepted only when Nubefact says SUNAT
/// accepted it; SUNAT's codes 2000 to 3999 are rejections; anything else is still pending.
async fn apply(document: &mut SalesDocument, reply: Reply) -> laravel::Result<()> {
    let body = match reply {
        Reply::NoAnswer => {
            return update!(document {
                provider_message: Some("Nubefact no respondió a tiempo. Se volverá a consultar.".to_string()),
            })
            .await;
        }
        Reply::Answered(body) => body,
    };

    if let Some(message) = error_message(&body) {
        return update!(document {
            sunat_status: Some(SunatStatus::Error),
            provider_status: Some("error".to_string()),
            provider_message: Some(truncate(&message, 1000)),
            provider_response_json: Some(body.clone()),
        })
        .await;
    }

    let accepted = body["aceptada_por_sunat"] == true;
    let status = if accepted {
        SunatStatus::Accepted
    } else if is_rejection(&body) {
        SunatStatus::Rejected
    } else {
        SunatStatus::PendingSubmission
    };

    let message = sunat_message(&body);
    let message = if message.is_empty() && status == SunatStatus::PendingSubmission {
        "Nubefact recibió el documento; falta la respuesta de SUNAT.".to_string()
    } else {
        message
    };

    let folder = format!("sales_documents/{}/{}", document.tenant_id, document.id);
    let xml_path = store_zip(&body, "xml_zip_base64", &format!("{folder}/xml.zip")).await?;
    let pdf_path = store_zip(&body, "pdf_zip_base64", &format!("{folder}/pdf.zip")).await?;
    let cdr_path = store_zip(&body, "cdr_zip_base64", &format!("{folder}/cdr.zip")).await?;

    let mut kept = body.clone();
    if let Some(fields) = kept.as_object_mut() {
        for field in ["xml_zip_base64", "pdf_zip_base64", "cdr_zip_base64"] {
            fields.remove(field);
        }
    }

    update!(document {
        sunat_status: Some(status),
        provider_status: Some(if accepted { "aceptada" } else { "enviada" }.to_string()),
        provider_message: (!message.is_empty()).then(|| truncate(&message, 1000)),
        provider_link: body["enlace"].as_str().map(|link| truncate(link, 300)),
        provider_response_json: Some(kept),
        xml_path: xml_path.or(document.xml_path.clone()),
        pdf_path: pdf_path.or(document.pdf_path.clone()),
        cdr_path: cdr_path.or(document.cdr_path.clone()),
    })
    .await
}

/// SUNAT's codes 2000 to 3999 are rejections.
fn is_rejection(body: &Value) -> bool {
    let code = body["sunat_responsecode"]
        .as_str()
        .and_then(|code| code.trim().parse::<u32>().ok())
        .or_else(|| {
            body["sunat_responsecode"]
                .as_u64()
                .and_then(|code| u32::try_from(code).ok())
        });

    code.is_some_and(|code| (2000..4000).contains(&code))
}

fn sunat_message(body: &Value) -> String {
    [
        &body["sunat_description"],
        &body["sunat_note"],
        &body["sunat_soap_error"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .filter(|text| !text.trim().is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

fn error_message(body: &Value) -> Option<String> {
    let errors = body.get("errors").filter(|errors| !errors.is_null())?;

    Some(match errors {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    })
}

/// Sends the low notice of an invoice or receipt whose request is already saved on the document.
pub async fn request_void(document_id: u64) -> laravel::Result<SalesDocument> {
    let mut document = SalesDocument::find_or_fail(document_id).await?;
    let Some(credentials) = credentials(document.tenant_id).await? else {
        update!(document {
            void_status: Some(VoidStatus::Error),
            void_message: Some("Configura la RUTA y el TOKEN de Nubefact en Empresa y documentos.".to_string()),
        })
        .await?;
        return Ok(document);
    };

    let reason = document.void_reason.clone().unwrap_or_default();
    let reply = nubefact::send(&credentials, &nubefact::void_payload(&document, &reason)).await?;
    apply_void(&mut document, reply).await?;

    Ok(document)
}

/// Asks how the low notice stands, sending it again when Nubefact doesn't know it.
pub async fn refresh_void(document_id: u64) -> laravel::Result<SalesDocument> {
    let mut document = SalesDocument::find_or_fail(document_id).await?;
    let Some(credentials) = credentials(document.tenant_id).await? else {
        return request_void(document.id).await;
    };

    match nubefact::send(&credentials, &nubefact::void_query_payload(&document)).await? {
        Reply::Answered(body) if error_message(&body).is_none() => {
            apply_void(&mut document, Reply::Answered(body)).await?;
            Ok(document)
        }
        Reply::Answered(_) => request_void(document.id).await,
        Reply::NoAnswer => {
            apply_void(&mut document, Reply::NoAnswer).await?;
            Ok(document)
        }
    }
}

/// Records Nubefact's answer about a low notice. The document is voided only when Nubefact says
/// SUNAT accepted the notice.
async fn apply_void(document: &mut SalesDocument, reply: Reply) -> laravel::Result<()> {
    let body = match reply {
        Reply::NoAnswer => {
            return update!(document {
                void_status: Some(VoidStatus::Pending),
                void_message: Some("Nubefact no respondió a tiempo. Se volverá a consultar.".to_string()),
            })
            .await;
        }
        Reply::Answered(body) => body,
    };

    if let Some(message) = error_message(&body) {
        return update!(document {
            void_status: Some(VoidStatus::Error),
            void_message: Some(truncate(&message, 1000)),
        })
        .await;
    }

    let message = sunat_message(&body);
    if body["aceptada_por_sunat"] == true {
        return update!(document {
            void_status: Some(VoidStatus::Accepted),
            void_message: (!message.is_empty()).then(|| truncate(&message, 1000)),
            voided_at: Some(laravel::now().timestamp()),
            sunat_status: Some(SunatStatus::Voided),
        })
        .await;
    }

    let (status, message) = if is_rejection(&body) {
        (VoidStatus::Rejected, message)
    } else if message.is_empty() {
        (
            VoidStatus::Pending,
            "Nubefact recibió la baja; falta la respuesta de SUNAT.".to_string(),
        )
    } else {
        (VoidStatus::Pending, message)
    };

    update!(document {
        void_status: Some(status),
        void_message: Some(truncate(&message, 1000)),
    })
    .await
}

/// Saves a base64 zip Nubefact sent, returning where it went.
async fn store_zip(body: &Value, field: &str, path: &str) -> laravel::Result<Option<String>> {
    let Some(encoded) = body[field].as_str().filter(|encoded| !encoded.trim().is_empty()) else {
        return Ok(None);
    };
    let Ok(bytes) = STANDARD.decode(encoded.trim()) else {
        tracing::warn!(field, "Nubefact sent a file that is not valid base64");
        return Ok(None);
    };
    storage::put(path, bytes).await?;

    Ok(Some(path.to_string()))
}

fn truncate(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}
