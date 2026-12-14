use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, SalesDocument};

pub async fn company(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ManageCompany)?;

    Ok(inertia::render("panel/billing/Company", props! {}))
}

pub async fn document(tenancy: Tenancy, sales_document: SalesDocument) -> laravel::Result<Page> {
    tenancy.ensure_owns(sales_document.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    Ok(inertia::render(
        "panel/billing/Document",
        props! {
            document_id => sales_document.id,
            full_number => sales_document.full_number,
        },
    ))
}
