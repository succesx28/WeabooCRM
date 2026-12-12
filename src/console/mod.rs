mod inspire;

use laravel::schedule::{self, Schedule};
use laravel::time::ToSpan;

use crate::models;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .call(expire_unpaid_orders)
        .name("expire-unpaid-orders")
        .every_minute()
        .without_overlapping_for(5.minutes());
}

/// Gives back the stock of orders nobody paid in time.
async fn expire_unpaid_orders() -> laravel::Result<()> {
    let expired = models::expire_unpaid_orders().await?;
    if expired > 0 {
        tracing::info!(expired, "cancelled unpaid orders whose reservation ran out");
    }

    Ok(())
}
