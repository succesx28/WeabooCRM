use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use super::checkout_pages::delivery_dates;
use super::ensure_open;
use super::orders::DeliverySlot;
use crate::models::Tenant;

#[laravel::query]
pub struct SlotFilters {
    #[validate(required)]
    date: Date,
}

#[derive(Serialize)]
pub struct SlotAvailability {
    value: DeliverySlot,
    available: bool,
}

/// Which time windows of a delivery day still take orders.
pub async fn index(tenant: Tenant, Query(filters): Query<SlotFilters>) -> laravel::Result<Json<Vec<SlotAvailability>>> {
    ensure_open(&tenant)?;
    let (rules, dates) = delivery_dates(&tenant).await?;
    let is_open_day = dates.contains(&filters.date);

    let mut slots = Vec::new();
    for slot in DeliverySlot::ALL {
        let available = is_open_day && rules.has_room(tenant.id, filters.date, slot.window().0).await?;
        slots.push(SlotAvailability { value: slot, available });
    }

    Ok(Json(slots))
}
