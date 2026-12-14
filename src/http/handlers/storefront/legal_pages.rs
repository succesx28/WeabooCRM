use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::{ensure_open, store_summary};
use crate::models::{StoreProfile, Tenant};

pub async fn privacy(tenant: Tenant) -> laravel::Result<Page> {
    let text = StoreProfile::of(tenant.id)
        .await?
        .and_then(|profile| profile.privacy_policy);
    render(tenant, "Política de privacidad", text).await
}

pub async fn terms(tenant: Tenant) -> laravel::Result<Page> {
    let text = StoreProfile::of(tenant.id).await?.and_then(|profile| profile.terms);
    render(tenant, "Términos y condiciones", text).await
}

async fn render(tenant: Tenant, title: &str, text: Option<String>) -> laravel::Result<Page> {
    ensure_open(&tenant)?;
    let text = text.filter(|text| !text.trim().is_empty()).or_abort(404)?;

    Ok(inertia::render(
        "store/Legal",
        props! {
            store => store_summary(&tenant).await?,
            title => title,
            text => text,
        },
    ))
}
