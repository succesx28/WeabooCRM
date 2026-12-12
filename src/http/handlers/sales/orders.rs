use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{
    Delivery, DeliveryStatus, DocumentType, Order, OrderItem, OrderStatus, OrderStatusChange, Payment, PaymentStatus,
    Permission, ReceiptType,
};

#[laravel::query]
pub struct OrderFilters {
    #[default]
    search: String,
    status: Option<OrderStatus>,
    payment_status: Option<PaymentStatus>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[derive(Serialize)]
pub struct OrderListItem {
    id: u64,
    order_number: String,
    billing_name: String,
    contact_phone: String,
    status: OrderStatus,
    payment_status: PaymentStatus,
    grand_total: Decimal,
    delivery_date: Option<Date>,
    district: Option<String>,
    reservation_expires_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(Serialize)]
pub struct OrderDetail {
    id: u64,
    order_number: String,
    status: OrderStatus,
    payment_status: PaymentStatus,
    receipt_type: ReceiptType,
    billing_document_type: DocumentType,
    billing_document_number: String,
    billing_name: String,
    contact_email: String,
    contact_phone: String,
    subtotal: Decimal,
    discount_total: Decimal,
    tax_total: Decimal,
    shipping_total: Decimal,
    grand_total: Decimal,
    customer_notes: Option<String>,
    reservation_expires_at: Option<Timestamp>,
    created_at: Timestamp,
    items: Vec<ItemResource>,
    delivery: Option<DeliveryResource>,
    payments: Vec<PaymentResource>,
    history: Vec<HistoryResource>,
    next_statuses: Vec<OrderStatus>,
}

#[derive(Serialize)]
pub struct ItemResource {
    product_id: u64,
    product_name: String,
    variant_name: String,
    sku: Option<String>,
    quantity: i32,
    unit_price: Decimal,
    line_total: Decimal,
}

#[derive(Serialize)]
pub struct DeliveryResource {
    delivery_date: Date,
    delivery_time_start: String,
    delivery_time_end: String,
    recipient_name: String,
    recipient_phone: String,
    address_text: String,
    reference: Option<String>,
    district: String,
    province: String,
    department: String,
    latitude: Option<Decimal>,
    longitude: Option<Decimal>,
    google_maps_url: Option<String>,
    delivery_status: DeliveryStatus,
}

#[derive(Serialize)]
pub struct PaymentResource {
    id: u64,
    provider: String,
    provider_payment_id: Option<String>,
    payment_method: String,
    amount: Decimal,
    status: PaymentStatus,
    failure_message: Option<String>,
    paid_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(Serialize)]
pub struct HistoryResource {
    old_status: Option<OrderStatus>,
    new_status: OrderStatus,
    comment: Option<String>,
    author_name: Option<String>,
    created_at: Timestamp,
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<OrderFilters>,
) -> laravel::Result<Json<Paginator<OrderListItem>>> {
    tenancy.authorize(Permission::ViewOrders)?;

    let mut orders = Order::query()
        .with(Order::delivery)
        .filter(Order::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Order::id.desc());

    let search = filters.search.trim();
    if !search.is_empty() {
        orders = orders.filter(
            Order::order_number.contains(search)
                | Order::billing_name.contains(search)
                | Order::billing_document_number.contains(search)
                | Order::contact_phone.contains(search),
        );
    }
    if let Some(status) = filters.status {
        orders = orders.filter(Order::status.eq(status));
    }
    if let Some(payment_status) = filters.payment_status {
        orders = orders.filter(Order::payment_status.eq(payment_status));
    }

    let page = orders
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?;

    Ok(Json(page.map(|order| {
        let delivery = order.delivery.as_ref();
        OrderListItem {
            delivery_date: delivery.map(|delivery| delivery.delivery_date),
            district: delivery.map(|delivery| delivery.district.clone()),
            id: order.id,
            order_number: order.order_number,
            billing_name: order.billing_name,
            contact_phone: order.contact_phone,
            status: order.status,
            payment_status: order.payment_status,
            grand_total: order.grand_total,
            reservation_expires_at: order.reservation_expires_at,
            created_at: order.created_at,
        }
    })))
}

pub async fn show(tenancy: Tenancy, order: Order) -> laravel::Result<Json<OrderDetail>> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    Ok(Json(detail(order.id).await?))
}

pub async fn detail(order_id: u64) -> laravel::Result<OrderDetail> {
    let order = Order::query()
        .with((
            Order::items.query(|items| items.order_by(OrderItem::id)),
            Order::delivery,
            Order::payments.query(|payments| payments.order_by(Payment::id.desc())),
            Order::history.query(|history| {
                history
                    .with(OrderStatusChange::author)
                    .order_by(OrderStatusChange::id.desc())
            }),
        ))
        .filter(Order::id.eq(order_id))
        .first()
        .await?
        .or_abort(404)?;

    Ok(OrderDetail {
        items: order.items.iter().map(item_resource).collect(),
        delivery: order.delivery.as_ref().map(delivery_resource),
        payments: order.payments.iter().map(payment_resource).collect(),
        history: order
            .history
            .iter()
            .map(|change| HistoryResource {
                old_status: change.old_status,
                new_status: change.new_status,
                comment: change.comment.clone(),
                author_name: change.author.as_ref().map(|author| author.name.clone()),
                created_at: change.created_at,
            })
            .collect(),
        next_statuses: order.status.staff_transitions().to_vec(),
        id: order.id,
        order_number: order.order_number.clone(),
        status: order.status,
        payment_status: order.payment_status,
        receipt_type: order.receipt_type,
        billing_document_type: order.billing_document_type,
        billing_document_number: order.billing_document_number.clone(),
        billing_name: order.billing_name.clone(),
        contact_email: order.contact_email.clone(),
        contact_phone: order.contact_phone.clone(),
        subtotal: order.subtotal.clone(),
        discount_total: order.discount_total.clone(),
        tax_total: order.tax_total.clone(),
        shipping_total: order.shipping_total.clone(),
        grand_total: order.grand_total.clone(),
        customer_notes: order.customer_notes.clone(),
        reservation_expires_at: order.reservation_expires_at,
        created_at: order.created_at,
    })
}

fn item_resource(item: &OrderItem) -> ItemResource {
    ItemResource {
        product_id: item.product_id,
        product_name: item.product_name_snapshot.clone(),
        variant_name: item.variant_name_snapshot.clone(),
        sku: item.sku_snapshot.clone(),
        quantity: item.quantity,
        unit_price: item.unit_price.clone(),
        line_total: item.line_total.clone(),
    }
}

fn delivery_resource(delivery: &Delivery) -> DeliveryResource {
    DeliveryResource {
        delivery_date: delivery.delivery_date,
        delivery_time_start: delivery.delivery_time_start.clone(),
        delivery_time_end: delivery.delivery_time_end.clone(),
        recipient_name: delivery.recipient_name.clone(),
        recipient_phone: delivery.recipient_phone.clone(),
        address_text: delivery.address_text.clone(),
        reference: delivery.reference.clone(),
        district: delivery.district.clone(),
        province: delivery.province.clone(),
        department: delivery.department.clone(),
        latitude: delivery.latitude.clone(),
        longitude: delivery.longitude.clone(),
        google_maps_url: delivery.google_maps_url.clone(),
        delivery_status: delivery.delivery_status,
    }
}

fn payment_resource(payment: &Payment) -> PaymentResource {
    PaymentResource {
        id: payment.id,
        provider: payment.provider.clone(),
        provider_payment_id: payment.provider_payment_id.clone(),
        payment_method: payment.payment_method.clone(),
        amount: payment.amount.clone(),
        status: payment.status,
        failure_message: payment.failure_message.clone(),
        paid_at: payment.paid_at,
        created_at: payment.created_at,
    }
}
