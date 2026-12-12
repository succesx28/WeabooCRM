use laravel::prelude::*;

use super::{UserSummary, assignable_members, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::Permission;

/// Whom the current user may assign records to.
pub async fn index(tenancy: Tenancy) -> laravel::Result<Json<Vec<UserSummary>>> {
    tenancy.authorize(Permission::ViewCrm)?;

    if restricted_to(&tenancy).is_some() {
        return Ok(Json(vec![UserSummary::from(&tenancy.user)]));
    }

    Ok(Json(assignable_members(tenancy.tenant_id()).await?))
}
