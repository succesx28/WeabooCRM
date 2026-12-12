//! Emails to store customers. Sent through the queue, so checkout never waits on the provider.

use laravel::mail::Mailable;
use serde::Serialize;

use crate::models::{Order, OrderItem, Tenant};

#[derive(Serialize)]
pub struct MailLine {
    pub name: String,
    pub variant_name: String,
    pub quantity: i32,
}

#[derive(Mailable, Serialize)]
#[mail(subject = "Recibimos tu pedido {order_number}")]
pub struct OrderPlaced {
    pub store_name: String,
    pub customer_name: String,
    pub order_number: String,
    pub total: String,
    pub lines: Vec<MailLine>,
    pub tracking_code: String,
    pub tracking_url: String,
    pub pays_online: bool,
}

#[derive(Mailable, Serialize)]
#[mail(subject = "Pago confirmado: pedido {order_number}")]
pub struct OrderPaid {
    pub store_name: String,
    pub order_number: String,
    pub total: String,
    pub lookup_url: String,
}

impl OrderPlaced {
    /// `tracking_code` is the plain code, which only exists while the order is being placed.
    pub async fn new(order: &Order, tracking_code: &str, pays_online: bool) -> laravel::Result<Self> {
        Ok(Self {
            store_name: Tenant::find_or_fail(order.tenant_id).await?.name,
            customer_name: order.billing_name.clone(),
            order_number: order.order_number.clone(),
            total: soles(order),
            lines: lines(order).await?,
            tracking_code: tracking_code.to_string(),
            tracking_url: format!("{}/pedido/{tracking_code}", app_url()),
            pays_online,
        })
    }
}

impl OrderPaid {
    pub async fn new(order: &Order) -> laravel::Result<Self> {
        Ok(Self {
            store_name: Tenant::find_or_fail(order.tenant_id).await?.name,
            order_number: order.order_number.clone(),
            total: soles(order),
            lookup_url: format!("{}/pedido", app_url()),
        })
    }
}

fn app_url() -> String {
    laravel::config().app.url.trim_end_matches('/').to_string()
}

fn soles(order: &Order) -> String {
    format!("S/ {}", order.grand_total)
}

async fn lines(order: &Order) -> laravel::Result<Vec<MailLine>> {
    Ok(OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::id)
        .get()
        .await?
        .into_iter()
        .map(|item| MailLine {
            name: item.product_name_snapshot,
            variant_name: item.variant_name_snapshot,
            quantity: item.quantity,
        })
        .collect())
}
