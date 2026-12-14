use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::Permission;

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewAuditLog)?;

    Ok(inertia::render("panel/reports/Audit", props! {}))
}
