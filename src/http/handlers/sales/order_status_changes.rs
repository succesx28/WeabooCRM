use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::orders::{OrderDetail, detail};
use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Delivery, DeliveryStatus, Order, OrderStatus, Permission};

#[laravel::input]
#[validate(authenticated)]
pub struct NewStatusChange {
    #[validate(required.message("Elige el nuevo estado."))]
    status: OrderStatus,
    #[validate(max_length(500))]
    comment: Option<String>,
}

pub async fn store(
    tenancy: Tenancy,
    order: Order,
    Valid(input): Valid<NewStatusChange>,
) -> laravel::Result<Json<OrderDetail>> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    let comment = input
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|comment| !comment.is_empty());

    if input.status == OrderStatus::Cancelled {
        Order::cancel(
            order.id,
            order.payment_status,
            comment.unwrap_or("Cancelado desde el panel."),
            Some(tenancy.user.id),
        )
        .await?;
    } else {
        db::transaction(async |_| {
            let mut order = Order::lock(order.id).await?;

            if !order.status.staff_transitions().contains(&input.status) {
                invalid!(status => "Ese cambio de estado no está permitido para este pedido.");
            }

            order
                .change_status(input.status, comment, Some(tenancy.user.id))
                .await?;

            let delivery_status = match input.status {
                OrderStatus::OutForDelivery => Some(DeliveryStatus::OnTheWay),
                OrderStatus::Delivered => Some(DeliveryStatus::Delivered),
                _ => None,
            };
            if let Some(delivery_status) = delivery_status
                && let Some(mut delivery) = Delivery::query()
                    .filter(Delivery::order_id.eq(order.id))
                    .first()
                    .await?
            {
                update!(delivery { delivery_status }).await?;
            }

            Ok(())
        })
        .await?;
    }

    tenancy
        .audit(
            AuditAction::OrderStatusChanged,
            (AuditEntity::Order, order.id),
            serde_json::json!({
                "order_number": order.order_number,
                "from": order.status,
                "to": input.status,
                "comment": comment,
            }),
        )
        .await?;

    Ok(Json(detail(order.id).await?))
}
