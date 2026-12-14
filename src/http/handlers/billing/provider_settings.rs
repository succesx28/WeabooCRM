use laravel::crypt;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::billing;
use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, CompanySettings, Permission};

#[laravel::input]
#[validate(authenticated)]
pub struct ProviderInput {
    #[validate(required.message("Ingresa la RUTA que te dio Nubefact."), max_length(300))]
    provider_url: String,
    /// Left out to keep the token already saved.
    #[validate(max_length(200))]
    provider_token: Sometimes<String>,
}

#[derive(Serialize)]
pub struct ProviderResource {
    provider: Option<String>,
    provider_url: Option<String>,
    has_token: bool,
    production_enabled: bool,
}

pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<ProviderResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let settings = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenancy.tenant_id()))
        .first()
        .await?;

    Ok(Json(resource(settings.as_ref())))
}

pub async fn update(tenancy: Tenancy, Valid(input): Valid<ProviderInput>) -> laravel::Result<Json<ProviderResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let Some(mut settings) = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenancy.tenant_id()))
        .first()
        .await?
    else {
        invalid!(provider_url => "Guarda primero los datos tributarios.");
    };

    let url = input.provider_url.trim().to_string();
    if let Some(message) = billing::url_error(&url) {
        invalid!(provider_url => message);
    }
    let token_changed = input
        .provider_token
        .present()
        .is_some_and(|token| !token.trim().is_empty());
    let token = match input.provider_token.present().map(|token| token.trim()) {
        Some(token) if !token.is_empty() => Some(crypt::encrypt_string(token)?),
        _ => settings.provider_token.clone(),
    };
    if token.is_none() {
        invalid!(provider_token => "Ingresa el TOKEN que te dio Nubefact.");
    }

    update!(settings {
        invoice_provider: Some(billing::PROVIDER.to_string()),
        provider_url: Some(url),
        provider_token: token,
    })
    .await?;
    // The token itself never reaches the trail: only that it was replaced.
    tenancy
        .audit(
            AuditAction::ProviderSettingsChanged,
            (AuditEntity::CompanySettings, settings.id),
            serde_json::json!({ "provider_url": settings.provider_url, "token_changed": token_changed }),
        )
        .await?;

    Ok(Json(resource(Some(&settings))))
}

fn resource(settings: Option<&CompanySettings>) -> ProviderResource {
    ProviderResource {
        provider: settings.and_then(|settings| settings.invoice_provider.clone()),
        provider_url: settings.and_then(|settings| settings.provider_url.clone()),
        has_token: settings.is_some_and(|settings| settings.provider_token.is_some()),
        production_enabled: billing::production_enabled(),
    }
}
