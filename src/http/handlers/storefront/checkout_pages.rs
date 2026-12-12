use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use serde::Serialize;

use super::ensure_open;
use super::orders::DeliverySlot;
use crate::models::{RESERVATION_MINUTES, Tenant};
use crate::payments::culqi;

/// Days a customer may pick for delivery, in Lima time: from tomorrow, for two weeks.
pub fn delivery_dates() -> laravel::Result<Vec<Date>> {
    let today = laravel::now().in_tz("America/Lima")?.date();

    Ok((1..=14).map(|days| today.plus(days.days())).collect())
}

#[derive(Serialize)]
pub struct SlotOption {
    value: DeliverySlot,
    start: &'static str,
    end: &'static str,
}

pub async fn show(tenant: Tenant) -> laravel::Result<Page> {
    ensure_open(&tenant)?;

    let slots: Vec<SlotOption> = DeliverySlot::ALL
        .into_iter()
        .map(|slot| {
            let (start, end) = slot.window();
            SlotOption {
                value: slot,
                start,
                end,
            }
        })
        .collect();

    Ok(inertia::render(
        "store/Checkout",
        props! {
            store => props! { name => tenant.name, slug => tenant.slug },
            delivery_dates => delivery_dates()?,
            delivery_slots => slots,
            payments => props! {
                public_key => culqi::public_key(),
                reservation_minutes => RESERVATION_MINUTES,
            },
        },
    ))
}
