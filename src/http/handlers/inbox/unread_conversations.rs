use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::crm::restricted_to;
use crate::http::tenancy::Tenancy;
use crate::models::{Conversation, Permission};

#[derive(Serialize)]
pub struct UnreadSummary {
    conversations: u64,
}

/// How many conversations the user can answer have messages nobody has read, for the menu badge.
pub async fn show(tenancy: Tenancy) -> laravel::Result<Json<UnreadSummary>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let mut unread = Conversation::query()
        .filter(Conversation::tenant_id.eq(tenancy.tenant_id()) & Conversation::unread_count.gt(0));
    if let Some(user_id) = restricted_to(&tenancy) {
        unread = unread.filter(Conversation::assigned_user_id.eq(user_id) | Conversation::assigned_user_id.is_null());
    }

    Ok(Json(UnreadSummary {
        conversations: unread.count().await?,
    }))
}
