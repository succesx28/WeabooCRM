use laravel::model::create;
use laravel::prelude::*;

use super::ensure_open;
use crate::models::{ContactSource, Lead, LeadStatus, Tenant};

#[laravel::input]
#[validate(anyone)]
pub struct ContactRequest {
    #[validate(required.message("Ingresa tu nombre."), max_length(160))]
    name: String,
    #[validate(
        required_without(email).message("Déjanos un teléfono o un correo."),
        regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido.")
    )]
    phone: Option<String>,
    #[transform(lowercase)]
    #[validate(email.message("Ingresa un correo válido."), max_length(160))]
    email: Option<String>,
    #[validate(required.message("Cuéntanos qué buscas."), max_length(2000))]
    message: String,
    #[validate(accepted.message("Acepta la política de privacidad para que te contactemos."))]
    accepts_privacy: bool,
    /// Left empty by people; bots that fill every field are dropped quietly.
    #[serde(default)]
    website: Option<String>,
}

/// A visitor asks to be contacted. It lands in the CRM as a new, unassigned lead from the web.
pub async fn store(tenant: Tenant, Valid(input): Valid<ContactRequest>) -> laravel::Result<StatusCode> {
    ensure_open(&tenant)?;

    if input
        .website
        .as_deref()
        .is_some_and(|website| !website.trim().is_empty())
    {
        return Ok(StatusCode::NO_CONTENT);
    }

    let clean = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let message = input.message.trim();
    let title: String = message.chars().take(80).collect();

    create!(Lead {
        tenant_id: tenant.id,
        title: format!("Consulta web: {title}"),
        contact_name: input.name.trim(),
        email: clean(input.email),
        phone: clean(input.phone),
        source: ContactSource::Web,
        status: LeadStatus::New,
        notes: Some(message.to_string()),
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}
