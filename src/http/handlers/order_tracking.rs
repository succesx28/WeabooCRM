//! The public order lookup at `/pedido/{tracking_code}`. Anyone holding the code sees the order's
//! progress, and nothing that identifies or reaches the buyer.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{
    DeliveryStatus, Order, OrderItem, OrderStatus, PaymentStatus, Tenant, is_tracking_code, tracking_code_hash,
};

#[derive(Serialize)]
pub struct TrackedOrder {
    store_name: String,
    order_number: String,
    status: OrderStatus,
    payment_status: PaymentStatus,
    delivery_status: Option<DeliveryStatus>,
    delivery_date: Option<Date>,
    delivery_window: Option<String>,
    district: Option<String>,
    items: Vec<TrackedItem>,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Serialize)]
pub struct TrackedItem {
    name: String,
    variant_name: String,
    quantity: i32,
}

pub async fn index() -> Page {
    inertia::render(
        "store/Tracking",
        props! { searched => false, order => None::<TrackedOrder> },
    )
}

/// Wrong format, unknown code and closed store all get the same "not found" answer, so the page
/// can't be used to learn which codes exist.
pub async fn show(Params(code): Params<String>) -> laravel::Result<Page> {
    let order = match is_tracking_code(&code) {
        true => find(&code).await?,
        false => None,
    };

    Ok(inertia::render("store/Tracking", props! { searched => true, order }))
}

async fn find(code: &str) -> laravel::Result<Option<TrackedOrder>> {
    let Some(order) = Order::query()
        .filter(Order::tracking_code_hash.eq(tracking_code_hash(code)?))
        .with((
            Order::tenant,
            Order::delivery,
            Order::items.query(|items| items.order_by(OrderItem::id)),
        ))
        .first()
        .await?
    else {
        return Ok(None);
    };

    let tenant: &Tenant = &order.tenant;
    if !tenant.is_active {
        return Ok(None);
    }

    let delivery = order.delivery.as_ref();

    Ok(Some(TrackedOrder {
        store_name: tenant.name.clone(),
        order_number: order.order_number.clone(),
        status: order.status,
        payment_status: order.payment_status,
        delivery_status: delivery.map(|delivery| delivery.delivery_status),
        delivery_date: delivery.map(|delivery| delivery.delivery_date),
        delivery_window: delivery
            .map(|delivery| format!("{} – {}", delivery.delivery_time_start, delivery.delivery_time_end)),
        district: delivery.map(|delivery| delivery.district.clone()),
        items: order
            .items
            .iter()
            .map(|item| TrackedItem {
                name: item.product_name_snapshot.clone(),
                variant_name: item.variant_name_snapshot.clone(),
                quantity: item.quantity,
            })
            .collect(),
        created_at: order.created_at,
        updated_at: order.updated_at,
    }))
}
