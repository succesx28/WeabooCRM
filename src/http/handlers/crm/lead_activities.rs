use laravel::pagination::Paginator;
use laravel::prelude::*;

use super::activities::{ActivityFilters, ActivityResource, NewActivity, Subject, feed, record};
use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::Lead;

pub async fn index(
    tenancy: Tenancy,
    lead: Lead,
    Query(filters): Query<ActivityFilters>,
) -> laravel::Result<Json<Paginator<ActivityResource>>> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;

    Ok(Json(
        feed(
            Subject::Lead {
                id: lead.id,
                customer_id: lead.customer_id,
            },
            filters,
        )
        .await?,
    ))
}

pub async fn store(
    tenancy: Tenancy,
    lead: Lead,
    Valid(input): Valid<NewActivity>,
) -> laravel::Result<(StatusCode, Json<ActivityResource>)> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;

    let subject = Subject::Lead {
        id: lead.id,
        customer_id: lead.customer_id,
    };
    Ok((StatusCode::CREATED, Json(record(&tenancy, subject, input).await?)))
}
