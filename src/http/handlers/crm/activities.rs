//! The activity log shared by leads and customers.

use laravel::model::create;
use laravel::pagination::Paginator;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{Activity, ActivityType};

#[laravel::query]
pub struct ActivityFilters {
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewActivity {
    #[validate(required.message("Elige el tipo de actividad."))]
    activity_type: ActivityType,
    #[validate(required.message("Describe la actividad."), max_length(1000))]
    description: String,
    /// When it happened; now if left out.
    occurred_at: Option<Timestamp>,
}

#[derive(Serialize)]
pub struct ActivityResource {
    id: u64,
    activity_type: ActivityType,
    description: String,
    occurred_at: Timestamp,
    author_name: Option<String>,
}

/// Where an activity is filed.
pub enum Subject {
    Customer(u64),
    Lead { id: u64, customer_id: Option<u64> },
}

pub async fn feed(subject: Subject, filters: ActivityFilters) -> laravel::Result<Paginator<ActivityResource>> {
    let activities = match subject {
        Subject::Customer(id) => Activity::query().filter(Activity::customer_id.eq(id)),
        Subject::Lead { id, .. } => Activity::query().filter(Activity::lead_id.eq(id)),
    };

    Ok(activities
        .with(Activity::author)
        .order_by(Activity::occurred_at.desc())
        .order_by(Activity::id.desc())
        .paginate(15)
        .page(Some(filters.page))
        .await?
        .map(resource))
}

pub async fn record(tenancy: &Tenancy, subject: Subject, input: NewActivity) -> laravel::Result<ActivityResource> {
    let now = laravel::now().timestamp();
    let occurred_at = input.occurred_at.unwrap_or(now);
    if occurred_at > now + 5.minutes() {
        invalid!(occurred_at => "Registra actividades que ya ocurrieron.");
    }

    let (customer_id, lead_id) = match subject {
        Subject::Customer(id) => (Some(id), None),
        Subject::Lead { id, customer_id } => (customer_id, Some(id)),
    };

    let activity = create!(Activity {
        tenant_id: tenancy.tenant_id(),
        customer_id,
        lead_id,
        user_id: Some(tenancy.user.id),
        activity_type: input.activity_type,
        description: input.description.trim(),
        occurred_at,
    })
    .await?;

    Ok(ActivityResource {
        id: activity.id,
        activity_type: activity.activity_type,
        description: activity.description,
        occurred_at: activity.occurred_at,
        author_name: Some(tenancy.user.name.clone()),
    })
}

fn resource(activity: Activity) -> ActivityResource {
    ActivityResource {
        author_name: activity.author.as_ref().map(|author| author.name.clone()),
        id: activity.id,
        activity_type: activity.activity_type,
        description: activity.description,
        occurred_at: activity.occurred_at,
    }
}
