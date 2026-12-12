use laravel::pagination::Paginator;
use laravel::prelude::*;

use super::activities::{ActivityFilters, ActivityResource, NewActivity, Subject, feed, record};
use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::Customer;

pub async fn index(
    tenancy: Tenancy,
    customer: Customer,
    Query(filters): Query<ActivityFilters>,
) -> laravel::Result<Json<Paginator<ActivityResource>>> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;

    Ok(Json(feed(Subject::Customer(customer.id), filters).await?))
}

pub async fn store(
    tenancy: Tenancy,
    customer: Customer,
    Valid(input): Valid<NewActivity>,
) -> laravel::Result<(StatusCode, Json<ActivityResource>)> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;

    let activity = record(&tenancy, Subject::Customer(customer.id), input).await?;
    Ok((StatusCode::CREATED, Json(activity)))
}
