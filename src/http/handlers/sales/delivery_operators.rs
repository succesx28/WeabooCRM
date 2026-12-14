use laravel::prelude::*;

use crate::http::handlers::crm::{UserSummary, members_with};
use crate::http::tenancy::Tenancy;
use crate::models::Permission;

/// Who may be given a delivery.
pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<Vec<UserSummary>>> {
    tenancy.authorize(Permission::ManageOrders)?;

    Ok(Json(
        members_with(tenancy.tenant_id(), Permission::ViewDeliveries).await?,
    ))
}
