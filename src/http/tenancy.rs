use laravel::auth::Authenticated;
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::db::Builder;
use laravel::prelude::*;

use crate::models::{AuditAction, AuditEntity, AuditLog, Membership, Permission, Role, Tenant, User};

const SESSION_KEY: &str = "tenant_id";

/// The signed-in user acting inside their current tenant.
///
/// The tenant always comes from the user's own active memberships. The session only remembers
/// which of those memberships is selected, so a client can never act inside a tenant it doesn't belong to.
pub struct Tenancy {
    pub user: User,
    pub membership: Membership,
}

impl Tenancy {
    pub fn tenant_id(&self) -> u64 {
        self.membership.tenant_id
    }

    pub fn tenant(&self) -> &Tenant {
        &self.membership.tenant
    }

    pub fn role(&self) -> Role {
        self.membership.role
    }

    pub fn can(&self, permission: Permission) -> bool {
        self.role().grants(permission)
    }

    pub fn authorize(&self, permission: Permission) -> laravel::Result<()> {
        if self.can(permission) {
            return Ok(());
        }

        Err(laravel::abort_with(403, "No tienes permiso para realizar esta acción."))
    }

    /// Writes what the user just did to the tenant's audit trail.
    pub async fn audit(
        &self,
        action: AuditAction,
        entity: (AuditEntity, u64),
        metadata: serde_json::Value,
    ) -> laravel::Result<()> {
        AuditLog::record(self.tenant_id(), Some(self.user.id), action, entity, metadata).await
    }

    /// Answers 404 for a record of another tenant, so its existence never leaks.
    pub fn ensure_owns(&self, tenant_id: u64) -> laravel::Result<()> {
        if tenant_id == self.tenant_id() {
            return Ok(());
        }

        Err(laravel::abort(404))
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Tenancy {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> laravel::Result<Self> {
        let Authenticated(user) = Authenticated::<User>::from_request_parts(parts, state).await?;
        let session = Session::from_request_parts(parts, state).await?;

        if !user.is_active {
            return Err(laravel::abort_with(403, "Tu cuenta está desactivada."));
        }

        let membership = current_membership(&user, &session)
            .await?
            .ok_or_else(|| laravel::abort_with(403, "No perteneces a ninguna empresa activa."))?;

        Ok(Self { user, membership })
    }
}

/// Finds the membership the session selected, falling back to the user's oldest active one.
pub async fn current_membership(user: &User, session: &Session) -> laravel::Result<Option<Membership>> {
    if let Some(tenant_id) = session.get::<u64>(SESSION_KEY) {
        let selected = active_memberships(user)
            .filter(Membership::tenant_id.eq(tenant_id))
            .first()
            .await?;

        if selected.is_some() {
            return Ok(selected);
        }
    }

    let fallback = active_memberships(user).order_by(Membership::id).first().await?;

    match &fallback {
        Some(membership) => session.put(SESSION_KEY, membership.tenant_id),
        None => session.forget(SESSION_KEY),
    }

    Ok(fallback)
}

pub fn select_tenant(session: &Session, membership: &Membership) {
    session.put(SESSION_KEY, membership.tenant_id);
}

pub fn active_memberships(user: &User) -> Builder<Membership> {
    Membership::query()
        .with(Membership::tenant)
        .filter(Membership::user_id.eq(user.id) & Membership::is_active.eq(true))
        .has_where(Membership::tenant, Tenant::is_active.eq(true))
}
