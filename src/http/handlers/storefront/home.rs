use laravel::inertia::{self, Page, props};
use serde::Serialize;

use super::{ensure_open, visible_categories};
use crate::models::Tenant;

#[derive(Serialize)]
pub struct StoreCategory {
    pub name: String,
    pub slug: String,
}

pub async fn show(tenant: Tenant) -> laravel::Result<Page> {
    ensure_open(&tenant)?;

    let categories: Vec<StoreCategory> = visible_categories(&tenant)
        .await?
        .into_iter()
        .map(|category| StoreCategory {
            name: category.name,
            slug: category.slug,
        })
        .collect();

    Ok(inertia::render(
        "store/Catalog",
        props! {
            store => props! { name => tenant.name, slug => tenant.slug },
            categories,
        },
    ))
}
