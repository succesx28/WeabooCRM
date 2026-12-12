use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::http::tenancy::{self, active_memberships};
use crate::models::{Membership, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TenantSelection {
    tenant_id: u64,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<TenantSelection>,
) -> laravel::Result<Redirect> {
    let membership = active_memberships(&user)
        .filter(Membership::tenant_id.eq(input.tenant_id))
        .first()
        .await?
        .or_abort(404)?;

    tenancy::select_tenant(&session, &membership);

    Ok(redirect!(dashboard::show))
}
