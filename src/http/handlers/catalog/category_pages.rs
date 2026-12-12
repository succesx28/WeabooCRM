use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::Permission;

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCatalog)?;

    Ok(inertia::render(
        "panel/catalog/categories/Index",
        props! { can_manage => tenancy.can(Permission::ManageCatalog) },
    ))
}
