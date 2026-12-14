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
    schedule
        .call(refresh_sales_documents)
        .name("refresh-sales-documents")
        .every_five_minutes()
        .without_overlapping_for(15.minutes());
    schedule
        .call(download_whatsapp_media)
        .name("download-whatsapp-media")
        .every_minute()
        .without_overlapping_for(10.minutes());
}

/// Keeps the photos, audios, videos and documents contacts send, before Meta lets them go.
async fn download_whatsapp_media() -> laravel::Result<()> {
    let downloaded = crate::whatsapp::download_pending_media(20).await?;
    if downloaded > 0 {
        tracing::info!(downloaded, "downloaded WhatsApp media");
    }

    Ok(())
}

/// Asks Nubefact about receipts, invoices and guides still waiting for SUNAT's answer.
async fn refresh_sales_documents() -> laravel::Result<()> {
    let checked = crate::billing::refresh_pending().await?;
    if checked > 0 {
        tracing::info!(checked, "refreshed sales documents waiting on the provider");
    }

    Ok(())
}

/// Gives back the stock of orders nobody paid in time.
async fn expire_unpaid_orders() -> laravel::Result<()> {
    let expired = models::expire_unpaid_orders().await?;
    if expired > 0 {
        tracing::info!(expired, "cancelled unpaid orders whose reservation ran out");
    }

    Ok(())
}
