use laravel::prelude::*;

use super::restricted_to;
use crate::http::handlers::crm::{UserSummary, members_with};
use crate::http::tenancy::Tenancy;
use crate::models::Permission;

/// Whom the current user may give tasks to.
pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<Vec<UserSummary>>> {
    tenancy.authorize(Permission::ViewTasks)?;

    if restricted_to(&tenancy).is_some() {
        return Ok(Json(vec![UserSummary::from(&tenancy.user)]));
    }

    Ok(Json(members_with(tenancy.tenant_id(), Permission::ViewTasks).await?))
}
