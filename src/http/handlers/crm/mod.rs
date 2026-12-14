//! Leads, customers and opportunities. A seller works only the records assigned to them; whoever
//! may manage the CRM sees the whole tenant and decides who works what.

pub mod activities;
pub mod assignees;
pub mod crm_pages;
pub mod customer_activities;
pub mod customer_orders;
pub mod customers;
pub mod lead_activities;
pub mod lead_conversions;
pub mod leads;
pub mod opportunities;

use laravel::validation::invalid;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Membership, Permission, Role, User};

/// The user a seller is limited to, or `None` when they see the whole tenant.
pub fn restricted_to(tenancy: &Tenancy) -> Option<u64> {
    (!tenancy.can(Permission::ManageCrm)).then_some(tenancy.user.id)
}

/// Answers 404 for a record of another tenant, or one assigned to someone else for a seller.
pub fn ensure_visible(tenancy: &Tenancy, tenant_id: u64, assigned_user_id: Option<u64>) -> laravel::Result<()> {
    tenancy.ensure_owns(tenant_id)?;
    tenancy.authorize(Permission::ViewCrm)?;

    match restricted_to(tenancy) {
        Some(user_id) if assigned_user_id != Some(user_id) => Err(laravel::abort(404)),
        _ => Ok(()),
    }
}

/// Who a new record goes to: a seller's own records are always theirs; a manager picks anyone
/// who works the CRM, or leaves it unassigned.
pub async fn assignee_for_new(tenancy: &Tenancy, requested: Option<u64>) -> laravel::Result<Option<u64>> {
    if let Some(user_id) = restricted_to(tenancy) {
        if requested.is_some_and(|requested| requested != user_id) {
            invalid!(assigned_user_id => "Solo puedes registrarlo a tu nombre.");
        }
        return Ok(Some(user_id));
    }

    ensure_assignable(tenancy, requested).await?;
    Ok(requested)
}

/// Checks a reassignment. Sellers can't hand their records to someone else.
pub async fn ensure_can_reassign(tenancy: &Tenancy, requested: Option<u64>) -> laravel::Result<()> {
    if restricted_to(tenancy).is_some() {
        invalid!(assigned_user_id => "Solo un administrador puede reasignar.");
    }

    ensure_assignable(tenancy, requested).await
}

async fn ensure_assignable(tenancy: &Tenancy, user_id: Option<u64>) -> laravel::Result<()> {
    let Some(user_id) = user_id else {
        return Ok(());
    };

    if !assignable_members(tenancy.tenant_id())
        .await?
        .iter()
        .any(|member| member.id == user_id)
    {
        invalid!(assigned_user_id => "Elige a un miembro activo que trabaje el CRM.");
    }

    Ok(())
}

#[derive(Serialize)]
pub struct UserSummary {
    pub id: u64,
    pub name: String,
}

impl From<&User> for UserSummary {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
        }
    }
}

/// Active members of the tenant whose role works the CRM.
pub async fn assignable_members(tenant_id: u64) -> laravel::Result<Vec<UserSummary>> {
    members_with(tenant_id, Permission::ViewCrm).await
}

/// Active members of the tenant whose role grants `permission`.
pub async fn members_with(tenant_id: u64, permission: Permission) -> laravel::Result<Vec<UserSummary>> {
    let crm_roles: Vec<Role> = [Role::SuperAdmin, Role::Admin, Role::Seller, Role::DeliveryOperator]
        .into_iter()
        .filter(|role| role.grants(permission))
        .collect();

    let memberships = Membership::query()
        .with(Membership::user)
        .filter(
            Membership::tenant_id.eq(tenant_id) & Membership::is_active.eq(true) & Membership::role.is_in(crm_roles),
        )
        .get()
        .await?;

    let mut members: Vec<UserSummary> = memberships
        .iter()
        .filter(|membership| membership.user.is_active)
        .map(|membership| UserSummary::from(&*membership.user))
        .collect();
    members.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(members)
}

/// Trims an optional text field, treating blank as absent.
pub fn clean(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Puts a change of owner on the audit trail; saving the same owner again is not one.
pub async fn audit_reassignment(
    tenancy: &Tenancy,
    entity: (AuditEntity, u64),
    from: Option<u64>,
    to: Option<u64>,
) -> laravel::Result<()> {
    if from == to {
        return Ok(());
    }

    tenancy
        .audit(
            AuditAction::Reassigned,
            entity,
            serde_json::json!({ "from": from, "to": to }),
        )
        .await
}
