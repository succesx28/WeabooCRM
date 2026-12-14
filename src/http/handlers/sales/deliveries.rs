use laravel::db::Builder;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;

use crate::http::handlers::crm::leads::today;
use crate::http::handlers::crm::{UserSummary, members_with};
use crate::http::handlers::storefront::orders::DeliverySlot;
use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Delivery, DeliveryStatus, Order, OrderItem, OrderStatus, Permission};

/// Orders that still have to reach, or already reached, the customer. Unpaid and cancelled ones
/// never go out.
const DISPATCHED: [OrderStatus; 5] = [
    OrderStatus::Paid,
    OrderStatus::Preparing,
    OrderStatus::ReadyForDelivery,
    OrderStatus::OutForDelivery,
    OrderStatus::Delivered,
];

#[laravel::query]
pub struct DeliveryFilters {
    date: Option<Date>,
    status: Option<DeliveryStatus>,
    operator_id: Option<u64>,
    #[default]
    unassigned: bool,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeliveryChanges {
    assigned_operator_id: Option<u64>,
    #[validate(required.message("Elige la fecha de entrega."))]
    delivery_date: Date,
    #[validate(required.message("Elige un horario de entrega."))]
    slot: DeliverySlot,
}

#[derive(Serialize)]
pub struct DeliveryResource {
    id: u64,
    order_id: u64,
    order_number: String,
    order_status: OrderStatus,
    delivery_date: Date,
    delivery_time_start: String,
    delivery_time_end: String,
    recipient_name: String,
    recipient_phone: String,
    address_text: String,
    reference: Option<String>,
    district: String,
    latitude: Option<Decimal>,
    longitude: Option<Decimal>,
    google_maps_url: Option<String>,
    delivery_status: DeliveryStatus,
    delivery_notes: Option<String>,
    customer_notes: Option<String>,
    operator: Option<UserSummary>,
    items: Vec<DeliveryItem>,
    updated_at: Timestamp,
}

#[derive(Serialize)]
pub struct DeliveryItem {
    name: String,
    quantity: i32,
}

/// The deliveries of paid orders the user may see: all of the store's for managers, only their own
/// for operators.
pub fn route(tenancy: &Tenancy) -> Builder<Delivery> {
    let deliveries = Delivery::query().has_where(
        Delivery::order,
        Order::tenant_id.eq(tenancy.tenant_id()) & Order::status.is_in(DISPATCHED),
    );

    if tenancy.can(Permission::ManageOrders) {
        deliveries
    } else {
        deliveries.filter(Delivery::assigned_operator_id.eq(tenancy.user.id))
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<DeliveryFilters>,
) -> laravel::Result<Json<Paginator<DeliveryResource>>> {
    tenancy.authorize(Permission::ViewDeliveries)?;

    let mut deliveries = route(&tenancy)
        .with((
            Delivery::order.with(Order::items.query(|items| items.order_by(OrderItem::id))),
            Delivery::operator,
        ))
        .order_by(Delivery::delivery_date)
        .order_by(Delivery::delivery_time_start)
        .order_by(Delivery::id);

    if tenancy.can(Permission::ManageOrders) {
        if filters.unassigned {
            deliveries = deliveries.filter(Delivery::assigned_operator_id.is_null());
        } else if let Some(operator_id) = filters.operator_id {
            deliveries = deliveries.filter(Delivery::assigned_operator_id.eq(operator_id));
        }
    }
    if let Some(date) = filters.date {
        deliveries = deliveries.filter(Delivery::delivery_date.eq(date));
    }
    if let Some(status) = filters.status {
        deliveries = deliveries.filter(Delivery::delivery_status.eq(status));
    }

    let page = deliveries
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?;

    Ok(Json(page.map(|delivery| resource(&delivery))))
}

/// Gives the delivery to an operator and sets its day and time window.
pub async fn update(
    tenancy: Tenancy,
    delivery: Delivery,
    Valid(input): Valid<DeliveryChanges>,
) -> laravel::Result<Json<DeliveryResource>> {
    let order = Order::find_or_fail(delivery.order_id).await?;
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    if !DISPATCHED.contains(&order.status) || order.status == OrderStatus::Delivered {
        invalid!(delivery_date => "Solo se programa la entrega de un pedido pagado que aún no se entregó.");
    }
    if matches!(
        delivery.delivery_status,
        DeliveryStatus::OnTheWay | DeliveryStatus::Delivered
    ) {
        invalid!(delivery_date => "La entrega ya salió; espera a que el repartidor la cierre.");
    }
    if input.delivery_date < today()? {
        invalid!(delivery_date => "Elige hoy o una fecha posterior.");
    }
    if let Some(operator_id) = input.assigned_operator_id
        && !members_with(tenancy.tenant_id(), Permission::ViewDeliveries)
            .await?
            .iter()
            .any(|member| member.id == operator_id)
    {
        invalid!(assigned_operator_id => "Elige a un miembro activo que reparta.");
    }

    let (start, end) = input.slot.window();
    let delivery_status = if input.assigned_operator_id.is_some() {
        DeliveryStatus::Scheduled
    } else {
        DeliveryStatus::Pending
    };
    let before = (
        delivery.assigned_operator_id,
        delivery.delivery_date,
        delivery.delivery_time_start.clone(),
    );

    let mut delivery = delivery;
    update!(delivery {
        assigned_operator_id: input.assigned_operator_id,
        delivery_date: input.delivery_date,
        delivery_time_start: start,
        delivery_time_end: end,
        delivery_status,
    })
    .await?;

    if before
        != (
            delivery.assigned_operator_id,
            delivery.delivery_date,
            delivery.delivery_time_start.clone(),
        )
    {
        tenancy
            .audit(
                AuditAction::DeliveryScheduled,
                (AuditEntity::Order, order.id),
                serde_json::json!({
                    "order_number": order.order_number,
                    "operator_id": input.assigned_operator_id,
                    "date": input.delivery_date,
                    "time": format!("{start}–{end}"),
                }),
            )
            .await?;
    }

    Ok(Json(find(delivery.id).await?))
}

pub async fn find(id: u64) -> laravel::Result<DeliveryResource> {
    let delivery = Delivery::query()
        .with((
            Delivery::order.with(Order::items.query(|items| items.order_by(OrderItem::id))),
            Delivery::operator,
        ))
        .filter(Delivery::id.eq(id))
        .first()
        .await?
        .or_abort(404)?;

    Ok(resource(&delivery))
}

/// Operators may only touch the deliveries given to them; managers, every one of their store.
pub async fn ensure_can_work(tenancy: &Tenancy, delivery: &Delivery) -> laravel::Result<Order> {
    let order = Order::find_or_fail(delivery.order_id).await?;
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ViewDeliveries)?;

    if !tenancy.can(Permission::ManageOrders) && delivery.assigned_operator_id != Some(tenancy.user.id) {
        return Err(laravel::abort(404));
    }

    Ok(order)
}

fn resource(delivery: &Delivery) -> DeliveryResource {
    let order = &delivery.order;

    DeliveryResource {
        id: delivery.id,
        order_id: order.id,
        order_number: order.order_number.clone(),
        order_status: order.status,
        delivery_date: delivery.delivery_date,
        delivery_time_start: delivery.delivery_time_start.clone(),
        delivery_time_end: delivery.delivery_time_end.clone(),
        recipient_name: delivery.recipient_name.clone(),
        recipient_phone: delivery.recipient_phone.clone(),
        address_text: delivery.address_text.clone(),
        reference: delivery.reference.clone(),
        district: delivery.district.clone(),
        latitude: delivery.latitude.clone(),
        longitude: delivery.longitude.clone(),
        google_maps_url: delivery.google_maps_url.clone(),
        delivery_status: delivery.delivery_status,
        delivery_notes: delivery.delivery_notes.clone(),
        customer_notes: order.customer_notes.clone(),
        operator: delivery.operator.as_ref().map(UserSummary::from),
        items: order
            .items
            .iter()
            .map(|item| DeliveryItem {
                name: format!("{} · {}", item.product_name_snapshot, item.variant_name_snapshot),
                quantity: item.quantity,
            })
            .collect(),
        updated_at: delivery.updated_at,
    }
}
