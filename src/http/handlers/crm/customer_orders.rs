use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use super::ensure_visible;
use crate::http::tenancy::Tenancy;
use crate::models::{Customer, Order, OrderStatus, PaymentStatus, Permission};

#[laravel::query]
pub struct CustomerOrderFilters {
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
}

#[derive(Serialize)]
pub struct CustomerOrder {
    id: u64,
    order_number: String,
    status: OrderStatus,
    payment_status: PaymentStatus,
    grand_total: Decimal,
    created_at: Timestamp,
}

pub async fn index(
    tenancy: Tenancy,
    customer: Customer,
    Query(filters): Query<CustomerOrderFilters>,
) -> laravel::Result<Json<Paginator<CustomerOrder>>> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    let page = Order::query()
        .filter(Order::customer_id.eq(customer.id))
        .order_by(Order::id.desc())
        .paginate(10)
        .page(Some(filters.page))
        .await?;

    Ok(Json(page.map(|order| CustomerOrder {
        id: order.id,
        order_number: order.order_number,
        status: order.status,
        payment_status: order.payment_status,
        grand_total: order.grand_total,
        created_at: order.created_at,
    })))
}
