use laravel::crypt;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Permission, WhatsappAccount};
use crate::whatsapp::cloud_api;

pub const WEBHOOK_PATH: &str = "/api/whatsapp/webhook";

#[laravel::input]
#[validate(authenticated)]
pub struct AccountInput {
    #[validate(
        required.message("Ingresa el identificador del número (Phone number ID)."),
        regex(r"\A[0-9]{5,40}\z").message("El Phone number ID solo tiene números.")
    )]
    phone_number_id: String,
    #[validate(regex(r"\A[0-9]{5,40}\z").message("El WhatsApp Business Account ID solo tiene números."))]
    business_account_id: Option<String>,
    #[validate(regex(r"\A\+?[0-9 ]{8,20}\z").message("Ingresa el número como se ve en WhatsApp, por ejemplo +51 987 654 321."))]
    display_phone_number: Option<String>,
    /// Left out to keep the token already saved.
    #[validate(max_length(1000))]
    access_token: Sometimes<String>,
    is_active: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct AccountResource {
    phone_number_id: Option<String>,
    business_account_id: Option<String>,
    display_phone_number: Option<String>,
    has_token: bool,
    is_active: bool,
    webhook_path: &'static str,
    /// Whether the server has the app secret and verify token Meta's webhook needs.
    webhook_ready: bool,
}

pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<AccountResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    Ok(Json(resource(account_of(tenancy.tenant_id()).await?.as_ref())))
}

pub async fn update(tenancy: Tenancy, Valid(input): Valid<AccountInput>) -> laravel::Result<Json<AccountResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let taken = WhatsappAccount::query()
        .filter(
            WhatsappAccount::phone_number_id.eq(&input.phone_number_id)
                & WhatsappAccount::tenant_id.ne(tenancy.tenant_id()),
        )
        .first()
        .await?;
    if taken.is_some() {
        invalid!(phone_number_id => "Ese número ya está conectado a otra empresa.");
    }

    let new_token = input
        .access_token
        .present()
        .map(|token| token.trim())
        .filter(|token| !token.is_empty())
        .map(crypt::encrypt_string)
        .transpose()?;
    let token_changed = new_token.is_some();
    let is_active = input.is_active.present().copied();
    let business_account_id = input.business_account_id.as_deref().filter(|id| !id.is_empty());
    let display_phone_number = input
        .display_phone_number
        .as_deref()
        .filter(|number| !number.is_empty());

    let account = match account_of(tenancy.tenant_id()).await? {
        Some(mut account) => {
            update!(account {
                phone_number_id: &input.phone_number_id,
                business_account_id,
                display_phone_number,
                access_token: new_token.unwrap_or_else(|| account.access_token.clone()),
                is_active: is_active.unwrap_or(account.is_active),
            })
            .await?;
            account
        }
        None => {
            let Some(access_token) = new_token else {
                invalid!(access_token => "Ingresa el token de acceso de Meta.");
            };
            create!(WhatsappAccount {
                tenant_id: tenancy.tenant_id(),
                phone_number_id: &input.phone_number_id,
                business_account_id,
                display_phone_number,
                access_token,
                is_active: is_active.unwrap_or(true),
            })
            .await?
        }
    };

    // The token itself never reaches the trail: only that it was replaced.
    tenancy
        .audit(
            AuditAction::WhatsappSettingsChanged,
            (AuditEntity::WhatsappAccount, account.id),
            serde_json::json!({
                "phone_number_id": account.phone_number_id,
                "is_active": account.is_active,
                "token_changed": token_changed,
            }),
        )
        .await?;

    Ok(Json(resource(Some(&account))))
}

pub async fn account_of(tenant_id: u64) -> laravel::Result<Option<WhatsappAccount>> {
    WhatsappAccount::query()
        .filter(WhatsappAccount::tenant_id.eq(tenant_id))
        .first()
        .await
}

fn resource(account: Option<&WhatsappAccount>) -> AccountResource {
    let settings = cloud_api::settings();
    let configured = |value: Option<String>| value.is_some_and(|value| !value.is_empty());

    AccountResource {
        phone_number_id: account.map(|account| account.phone_number_id.clone()),
        business_account_id: account.and_then(|account| account.business_account_id.clone()),
        display_phone_number: account.and_then(|account| account.display_phone_number.clone()),
        has_token: account.is_some(),
        is_active: account.is_some_and(|account| account.is_active),
        webhook_path: WEBHOOK_PATH,
        webhook_ready: configured(settings.app_secret) && configured(settings.verify_token),
    }
}
