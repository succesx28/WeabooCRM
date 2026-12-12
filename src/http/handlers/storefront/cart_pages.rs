use laravel::inertia::{self, Page, props};

use super::ensure_open;
use crate::models::Tenant;

pub async fn show(tenant: Tenant) -> laravel::Result<Page> {
    ensure_open(&tenant)?;

    Ok(inertia::render(
        "store/Cart",
        props! { store => props! { name => tenant.name, slug => tenant.slug } },
    ))
}
