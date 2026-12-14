use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use serde_json::Value;

use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, AuditLog, Permission};

#[laravel::query]
pub struct AuditFilters {
    action: Option<AuditAction>,
    entity_type: Option<AuditEntity>,
    entity_id: Option<u64>,
    user_id: Option<u64>,
    from: Option<Date>,
    to: Option<Date>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 25]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[derive(Serialize)]
pub struct AuditResource {
    id: u64,
    action: AuditAction,
    entity_type: AuditEntity,
    entity_id: u64,
    metadata: Option<Value>,
    ip_address: Option<String>,
    author_name: Option<String>,
    created_at: Timestamp,
}

impl From<AuditLog> for AuditResource {
    fn from(log: AuditLog) -> Self {
        Self {
            author_name: log.author.as_ref().map(|user| user.name.clone()),
            id: log.id,
            action: log.action,
            entity_type: log.entity_type,
            entity_id: log.entity_id,
            metadata: log.metadata_json,
            ip_address: log.ip_address,
            created_at: log.created_at,
        }
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<AuditFilters>,
) -> laravel::Result<Json<Paginator<AuditResource>>> {
    tenancy.authorize(Permission::ViewAuditLog)?;

    let lima = |date: Date| -> laravel::Result<Timestamp> { Ok(date.in_tz("America/Lima")?.timestamp()) };

    let mut logs = AuditLog::query()
        .with(AuditLog::author)
        .filter(AuditLog::tenant_id.eq(tenancy.tenant_id()))
        .order_by(AuditLog::id.desc());

    if let Some(action) = filters.action {
        logs = logs.filter(AuditLog::action.eq(action));
    }
    if let Some(entity_type) = filters.entity_type {
        logs = logs.filter(AuditLog::entity_type.eq(entity_type));
        if let Some(entity_id) = filters.entity_id {
            logs = logs.filter(AuditLog::entity_id.eq(entity_id));
        }
    }
    if let Some(user_id) = filters.user_id {
        logs = logs.filter(AuditLog::user_id.eq(user_id));
    }
    if let Some(from) = filters.from {
        logs = logs.filter(AuditLog::created_at.ge(lima(from)?));
    }
    if let Some(to) = filters.to {
        logs = logs.filter(AuditLog::created_at.lt(lima(to.checked_add(1.day())?)?));
    }

    let page = logs
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(AuditResource::from);

    Ok(Json(page))
}
