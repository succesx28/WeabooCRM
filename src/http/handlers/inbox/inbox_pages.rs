//! The inbox's Inertia pages. They carry only flags; the conversations load on their own.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use super::whatsapp_settings::account_of;
use crate::http::tenancy::Tenancy;
use crate::models::Permission;

/// A link straight to one conversation, such as from the customer's page.
#[laravel::query]
pub struct InboxLink {
    conversation: Option<u64>,
}

pub async fn index(tenancy: Tenancy, Query(link): Query<InboxLink>) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewCrm)?;
    let account = account_of(tenancy.tenant_id()).await?;

    Ok(inertia::render(
        "panel/inbox/Index",
        props! {
            can_manage => tenancy.can(Permission::ManageCrm),
            can_configure => tenancy.can(Permission::ManageCompany),
            can_view_orders => tenancy.can(Permission::ViewOrders),
            is_connected => account.is_some_and(|account| account.is_active),
            user_id => tenancy.user.id,
            selected_id => link.conversation,
        },
    ))
}

pub async fn settings(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ManageCompany)?;

    Ok(inertia::render("panel/inbox/Settings", props! {}))
}
