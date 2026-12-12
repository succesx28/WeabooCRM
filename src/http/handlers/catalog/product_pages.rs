use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, Product};

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCatalog)?;

    Ok(inertia::render(
        "panel/catalog/products/Index",
        props! { can_manage => tenancy.can(Permission::ManageCatalog) },
    ))
}

pub async fn edit(tenancy: Tenancy, product: Product) -> laravel::Result<Page> {
    tenancy.ensure_owns(product.tenant_id)?;
    tenancy.authorize(Permission::ViewCatalog)?;

    Ok(inertia::render(
        "panel/catalog/products/Edit",
        props! {
            product_id => product.id,
            product_name => product.name,
            can_manage => tenancy.can(Permission::ManageCatalog),
        },
    ))
}
