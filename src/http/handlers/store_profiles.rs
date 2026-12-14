use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, StoreProfile};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProfileInput {
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido."))]
    contact_phone: Option<String>,
    #[transform(lowercase)]
    #[validate(email.message("Ingresa un correo válido."), max_length(160))]
    contact_email: Option<String>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa el número con código de país, por ejemplo +51 987 654 321."))]
    whatsapp_phone: Option<String>,
    #[validate(max_length(300))]
    address: Option<String>,
    #[validate(max_length(200))]
    opening_hours: Option<String>,
    #[validate(max_length(20000))]
    privacy_policy: Option<String>,
    #[validate(max_length(20000))]
    terms: Option<String>,
}

#[derive(Serialize, Default)]
pub struct StoreProfileResource {
    contact_phone: Option<String>,
    contact_email: Option<String>,
    whatsapp_phone: Option<String>,
    address: Option<String>,
    opening_hours: Option<String>,
    privacy_policy: Option<String>,
    terms: Option<String>,
}

impl From<StoreProfile> for StoreProfileResource {
    fn from(profile: StoreProfile) -> Self {
        Self {
            contact_phone: profile.contact_phone,
            contact_email: profile.contact_email,
            whatsapp_phone: profile.whatsapp_phone,
            address: profile.address,
            opening_hours: profile.opening_hours,
            privacy_policy: profile.privacy_policy,
            terms: profile.terms,
        }
    }
}

pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<StoreProfileResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    Ok(Json(
        StoreProfile::of(tenancy.tenant_id())
            .await?
            .map(StoreProfileResource::from)
            .unwrap_or_default(),
    ))
}

pub async fn update(
    tenancy: Tenancy,
    Valid(input): Valid<StoreProfileInput>,
) -> laravel::Result<Json<StoreProfileResource>> {
    tenancy.authorize(Permission::ManageCompany)?;

    let clean = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let contact_phone = clean(input.contact_phone);
    let contact_email = clean(input.contact_email);
    let whatsapp_phone = clean(input.whatsapp_phone);
    let address = clean(input.address);
    let opening_hours = clean(input.opening_hours);
    let privacy_policy = clean(input.privacy_policy);
    let terms = clean(input.terms);

    let profile = match StoreProfile::of(tenancy.tenant_id()).await? {
        Some(mut profile) => {
            update!(profile {
                contact_phone,
                contact_email,
                whatsapp_phone,
                address,
                opening_hours,
                privacy_policy,
                terms,
            })
            .await?;
            profile
        }
        None => {
            create!(StoreProfile {
                tenant_id: tenancy.tenant_id(),
                contact_phone,
                contact_email,
                whatsapp_phone,
                address,
                opening_hours,
                privacy_policy,
                terms,
            })
            .await?
        }
    };

    Ok(Json(profile.into()))
}
