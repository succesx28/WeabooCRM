use laravel::prelude::*;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{Category, Permission};

#[derive(Serialize)]
pub struct CategoryOption {
    id: u64,
    name: String,
    is_active: bool,
}

/// Every category of the tenant, for selects and filters.
pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<Vec<CategoryOption>>> {
    tenancy.authorize(Permission::ViewCatalog)?;

    let categories = Category::query()
        .filter(Category::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Category::name)
        .get()
        .await?;

    Ok(Json(
        categories
            .into_iter()
            .map(|category| CategoryOption {
                id: category.id,
                name: category.name,
                is_active: category.is_active,
            })
            .collect(),
    ))
}
