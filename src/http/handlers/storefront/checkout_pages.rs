use laravel::inertia::{self, Page, props};
use laravel::time::civil::Date;
use serde::Serialize;

use super::ensure_open;
use super::orders::DeliverySlot;
use crate::models::{DeliveryRules, RESERVATION_MINUTES, Tenant};
use crate::payments::culqi;

/// Days a customer may pick for delivery under the store's rules, counted from today in Lima.
pub async fn delivery_dates(tenant: &Tenant) -> laravel::Result<(DeliveryRules, Vec<Date>)> {
    let rules = DeliveryRules::of(tenant.id).await?;
    let dates = rules.dates(laravel::now().in_tz("America/Lima")?.date());

    Ok((rules, dates))
}

#[derive(Serialize)]
pub struct SlotOption {
    value: DeliverySlot,
    start: &'static str,
    end: &'static str,
}

pub fn slot_options() -> Vec<SlotOption> {
    DeliverySlot::ALL
        .into_iter()
        .map(|slot| {
            let (start, end) = slot.window();
            SlotOption {
                value: slot,
                start,
                end,
            }
        })
        .collect()
}

pub async fn show(tenant: Tenant) -> laravel::Result<Page> {
    ensure_open(&tenant)?;
    let (rules, dates) = delivery_dates(&tenant).await?;

    Ok(inertia::render(
        "store/Checkout",
        props! {
            store => super::store_summary(&tenant).await?,
            delivery_dates => dates,
            shipping => props! {
                cost => rules.shipping_cost,
                free_from => rules.free_shipping_from,
            },
            delivery_slots => slot_options(),
            payments => props! {
                public_key => culqi::public_key(),
                reservation_minutes => RESERVATION_MINUTES,
            },
        },
    ))
}
