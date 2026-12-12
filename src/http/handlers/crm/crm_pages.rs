//! The CRM's Inertia pages. They carry only ids and flags; each section loads its own data.

use laravel::inertia::{self, Page, props};

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Customer, Lead, Permission};

pub async fn customers(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCrm)?;

    Ok(inertia::render(
        "panel/crm/customers/Index",
        props! { can_manage => tenancy.can(Permission::ManageCrm) },
    ))
}

pub async fn customer(tenancy: Tenancy, customer: Customer) -> laravel::Result<Page> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;

    Ok(inertia::render(
        "panel/crm/customers/Show",
        props! {
            customer_id => customer.id,
            customer_name => customer.display_name(),
            can_manage => tenancy.can(Permission::ManageCrm),
            can_view_orders => tenancy.can(Permission::ViewOrders),
        },
    ))
}

pub async fn leads(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCrm)?;

    Ok(inertia::render(
        "panel/crm/leads/Index",
        props! { can_manage => tenancy.can(Permission::ManageCrm) },
    ))
}

pub async fn lead(tenancy: Tenancy, lead: Lead) -> laravel::Result<Page> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;

    Ok(inertia::render(
        "panel/crm/leads/Show",
        props! {
            lead_id => lead.id,
            lead_title => lead.title,
            can_manage => tenancy.can(Permission::ManageCrm),
        },
    ))
}

pub async fn opportunities(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCrm)?;

    Ok(inertia::render(
        "panel/crm/opportunities/Index",
        props! { can_manage => tenancy.can(Permission::ManageCrm) },
    ))
}
