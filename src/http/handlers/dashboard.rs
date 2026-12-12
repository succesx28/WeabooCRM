use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::Permission;

#[laravel::auth::page(home)]
pub async fn show(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewDashboard)?;

    Ok(inertia::render("panel/Dashboard", props! {}))
}
