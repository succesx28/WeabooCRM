use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::tenancy::{active_memberships, current_membership};
use crate::models::{Membership, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => auth(request).await?,
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

async fn auth(request: &Request) -> laravel::Result<Value> {
    let Some(user) = request.user::<User>().await? else {
        return Ok(Value::Null);
    };
    let session = request.session()?;

    let membership = current_membership(&user, session).await?;
    let tenants = active_memberships(&user).order_by(Membership::tenant_id).get().await?;

    Ok(json!({
        "user": { "id": user.id, "name": user.name, "email": user.email },
        "tenant": membership.as_ref().map(|membership| json!({
            "id": membership.tenant_id,
            "name": membership.tenant.name,
            "slug": membership.tenant.slug,
        })),
        "role": membership.as_ref().map(|membership| membership.role),
        "permissions": membership.as_ref().map(|membership| membership.role.permissions()).unwrap_or_default(),
        "tenants": tenants.iter().map(|membership| json!({
            "id": membership.tenant_id,
            "name": membership.tenant.name,
        })).collect::<Vec<_>>(),
    }))
}
