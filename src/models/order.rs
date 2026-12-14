use hmac::{Hmac, KeyInit, Mac};
use laravel::db;
use laravel::model::{BelongsTo, HasMany, HasOne, create, model, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::models::{Customer, DocumentType, InventoryMovement, MovementType, Payment, StockChange, Tenant, User};

/// How long an unpaid order holds its stock when online payment is available.
pub const RESERVATION_MINUTES: i64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    PendingPayment,
    Paid,
    Preparing,
    ReadyForDelivery,
    OutForDelivery,
    Delivered,
    Cancelled,
    Refunded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Processing,
    Paid,
    Failed,
    Expired,
    Refunded,
    PartiallyRefunded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptType {
    Boleta,
    Factura,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryStatus {
    Pending,
    Scheduled,
    OnTheWay,
    Delivered,
    Failed,
}

#[model]
pub struct Order {
    pub id: u64,
    pub tenant_id: u64,
    /// Per-store counter behind `order_number`.
    pub sequence: u32,
    pub order_number: String,
    #[serde(skip)]
    pub tracking_code_hash: String,
    pub customer_id: u64,
    pub seller_id: Option<u64>,
    pub status: OrderStatus,
    pub payment_status: PaymentStatus,
    pub receipt_type: ReceiptType,
    pub billing_document_type: DocumentType,
    pub billing_document_number: String,
    pub billing_name: String,
    pub contact_email: String,
    pub contact_phone: String,
    pub subtotal: Decimal,
    pub discount_total: Decimal,
    pub tax_total: Decimal,
    pub shipping_total: Decimal,
    pub grand_total: Decimal,
    pub currency: String,
    pub customer_notes: Option<String>,
    /// When an unpaid order gives its reserved stock back. `None` holds it until someone cancels.
    pub reservation_expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
    #[has_many]
    pub items: HasMany<OrderItem>,
    #[has_one]
    pub delivery: HasOne<Option<Delivery>>,
    #[has_many]
    pub history: HasMany<OrderStatusChange>,
    #[has_many]
    pub payments: HasMany<Payment>,
}

impl OrderStatus {
    /// The next steps staff may take by hand. Payment is never one of them: only the provider's
    /// confirmation marks an order paid.
    pub fn staff_transitions(self) -> &'static [OrderStatus] {
        use OrderStatus::*;

        match self {
            PendingPayment => &[Cancelled],
            Paid => &[Preparing],
            Preparing => &[ReadyForDelivery],
            ReadyForDelivery => &[OutForDelivery],
            OutForDelivery => &[Delivered],
            Delivered | Cancelled | Refunded => &[],
        }
    }
}

impl Order {
    /// The order's row, locked until the surrounding transaction ends.
    pub async fn lock(id: u64) -> laravel::Result<Order> {
        Order::query()
            .filter(Order::id.eq(id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)
    }

    pub fn amount_in_cents(&self) -> i64 {
        (self.grand_total.clone() * Decimal::from(100))
            .round(0)
            .to_i64()
            .unwrap_or_default()
    }

    /// Moves the order to a new status and writes the change to its history.
    pub async fn change_status(
        &mut self,
        new_status: OrderStatus,
        comment: Option<&str>,
        changed_by: Option<u64>,
    ) -> laravel::Result<()> {
        let old_status = self.status;
        update!(self { status: new_status }).await?;
        OrderStatusChange::record(self, Some(old_status), new_status, comment, changed_by).await
    }

    /// Takes the ordered units out of stock until the order is paid or released.
    pub async fn reserve_stock(&self, lines: &[(u64, i32)]) -> laravel::Result<()> {
        for &(variant_id, quantity) in lines {
            InventoryMovement::record(
                variant_id,
                StockChange {
                    movement_type: MovementType::Reservation,
                    quantity,
                    notes: Some(format!("Pedido {}", self.order_number)),
                    created_by: None,
                    reference: Some(("order", self.id)),
                },
            )
            .await?;
        }

        Ok(())
    }

    /// Gives the reserved units back to stock.
    pub async fn release_stock(&self, created_by: Option<u64>) -> laravel::Result<()> {
        // Gives back what the ledger says this order still holds, so an order placed before stock
        // was reserved, or one already released, gives nothing back.
        let movements = InventoryMovement::query()
            .filter(
                InventoryMovement::reference_type.eq("order")
                    & InventoryMovement::reference_id.eq(self.id)
                    & InventoryMovement::movement_type.is_in([MovementType::Reservation, MovementType::Release]),
            )
            .get()
            .await?;

        let mut held = std::collections::BTreeMap::<u64, i32>::new();
        for movement in movements {
            *held.entry(movement.variant_id).or_default() -= movement.quantity;
        }

        for (variant_id, quantity) in held {
            if quantity <= 0 {
                continue;
            }
            InventoryMovement::record(
                variant_id,
                StockChange {
                    movement_type: MovementType::Release,
                    quantity,
                    notes: Some(format!("Pedido {} cancelado", self.order_number)),
                    created_by,
                    reference: Some(("order", self.id)),
                },
            )
            .await?;
        }

        Ok(())
    }

    /// Cancels an unpaid order and gives its stock back. Paid orders need a refund instead.
    pub async fn cancel(
        id: u64,
        payment_status: PaymentStatus,
        comment: &str,
        changed_by: Option<u64>,
    ) -> laravel::Result<Order> {
        db::transaction(async |_| {
            let mut order = Order::lock(id).await?;

            if order.status != OrderStatus::PendingPayment || order.payment_status == PaymentStatus::Processing {
                laravel::validation::invalid!(status => "Solo se puede cancelar un pedido pendiente de pago sin cobro en curso.");
            }

            order.release_stock(changed_by).await?;
            update!(order {
                payment_status,
                reservation_expires_at: None::<Timestamp>,
            })
            .await?;
            order.change_status(OrderStatus::Cancelled, Some(comment), changed_by).await?;

            Ok(order)
        })
        .await
    }
}

/// Cancels unpaid orders whose reservation ran out, returning how many it cancelled. A payment
/// still being confirmed keeps its order: the provider's answer decides it.
pub async fn expire_unpaid_orders() -> laravel::Result<u64> {
    let due = Order::query()
        .filter(
            Order::status.eq(OrderStatus::PendingPayment)
                & Order::payment_status.ne(PaymentStatus::Processing)
                & Order::reservation_expires_at.lt(laravel::now().timestamp()),
        )
        .get()
        .await?;

    let mut expired = 0;
    for order in due {
        match Order::cancel(order.id, PaymentStatus::Expired, "Venció el plazo para pagar.", None).await {
            Ok(_) => expired += 1,
            // Paid or picked up for payment since the query ran.
            Err(error) if error.status() == StatusCode::UNPROCESSABLE_ENTITY => {}
            Err(error) => return Err(error),
        }
    }

    Ok(expired)
}

#[model(table = "order_status_history")]
pub struct OrderStatusChange {
    pub id: u64,
    pub tenant_id: u64,
    pub order_id: u64,
    pub old_status: Option<OrderStatus>,
    pub new_status: OrderStatus,
    pub comment: Option<String>,
    pub changed_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "changed_by")]
    pub author: BelongsTo<Option<User>>,
}

impl OrderStatusChange {
    pub async fn record(
        order: &Order,
        old_status: Option<OrderStatus>,
        new_status: OrderStatus,
        comment: Option<&str>,
        changed_by: Option<u64>,
    ) -> laravel::Result<()> {
        create!(OrderStatusChange {
            tenant_id: order.tenant_id,
            order_id: order.id,
            old_status,
            new_status,
            comment,
            changed_by,
        })
        .await?;

        Ok(())
    }
}

/// The public tracking code: 16 random digits from the operating system's secure generator.
pub fn new_tracking_code() -> laravel::Result<String> {
    const SPACE: u64 = 10_000_000_000_000_000;
    // Values past the last whole multiple of SPACE would make low codes more likely.
    const LIMIT: u64 = u64::MAX - u64::MAX % SPACE;

    loop {
        let value = getrandom::u64().map_err(|error| laravel::Error::msg(error.to_string()))?;
        if value < LIMIT {
            return Ok(format!("{:016}", value % SPACE));
        }
    }
}

/// What the database stores instead of the code: an HMAC under the application key, so a leaked
/// table can't be turned back into working codes by trying all of them.
pub fn tracking_code_hash(code: &str) -> laravel::Result<String> {
    let key = laravel::config()
        .app
        .key
        .clone()
        .ok_or_else(|| laravel::Error::msg("APP_KEY is not set"))?;
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(b"order-tracking:");
    mac.update(code.as_bytes());

    Ok(hex::encode(mac.finalize().into_bytes()))
}

pub fn is_tracking_code(code: &str) -> bool {
    code.len() == 16 && code.bytes().all(|byte| byte.is_ascii_digit())
}

/// A line of an order. Names, SKU and prices are copied, so the order reads the same after the
/// catalog changes.
#[model(table = "order_items")]
pub struct OrderItem {
    pub id: u64,
    pub order_id: u64,
    pub product_id: u64,
    pub variant_id: Option<u64>,
    pub product_name_snapshot: String,
    pub variant_name_snapshot: String,
    pub sku_snapshot: Option<String>,
    pub quantity: i32,
    pub unit_price: Decimal,
    pub discount_amount: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
}

#[model]
pub struct Delivery {
    pub id: u64,
    pub order_id: u64,
    pub delivery_date: Date,
    pub delivery_time_start: String,
    pub delivery_time_end: String,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub address_text: String,
    pub reference: Option<String>,
    pub district: String,
    pub province: String,
    pub department: String,
    pub latitude: Option<Decimal>,
    pub longitude: Option<Decimal>,
    pub google_maps_url: Option<String>,
    pub delivery_status: DeliveryStatus,
    pub delivery_notes: Option<String>,
    pub assigned_operator_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to(foreign_key = "assigned_operator_id")]
    pub operator: BelongsTo<Option<User>>,
}

/// A store's delivery rules as saved in the panel. Read them through `DeliveryRules`, which falls
/// back to the defaults while a store hasn't saved any.
#[model]
pub struct DeliverySettings {
    pub id: u64,
    pub tenant_id: u64,
    #[default]
    pub min_days_ahead: i32,
    #[default]
    pub max_days_ahead: i32,
    #[default]
    pub closed_weekdays: db::Json<Vec<i8>>,
    pub slot_capacity: Option<i32>,
    #[default]
    pub shipping_cost: Decimal,
    pub free_shipping_from: Option<Decimal>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeliveryRules {
    pub min_days_ahead: i32,
    pub max_days_ahead: i32,
    pub closed_weekdays: Vec<i8>,
    pub slot_capacity: Option<i32>,
    pub shipping_cost: Decimal,
    pub free_shipping_from: Option<Decimal>,
}

impl Default for DeliveryRules {
    fn default() -> Self {
        Self {
            min_days_ahead: 1,
            max_days_ahead: 14,
            closed_weekdays: Vec::new(),
            slot_capacity: None,
            shipping_cost: Decimal::from(0),
            free_shipping_from: None,
        }
    }
}

impl DeliveryRules {
    pub async fn of(tenant_id: u64) -> laravel::Result<Self> {
        let settings = DeliverySettings::query()
            .filter(DeliverySettings::tenant_id.eq(tenant_id))
            .first()
            .await?;

        Ok(settings.map_or_else(Self::default, |settings| Self {
            min_days_ahead: settings.min_days_ahead,
            max_days_ahead: settings.max_days_ahead,
            closed_weekdays: settings.closed_weekdays.0,
            slot_capacity: settings.slot_capacity,
            shipping_cost: settings.shipping_cost,
            free_shipping_from: settings.free_shipping_from,
        }))
    }

    /// The days a customer may pick, counted from `today` in Lima, skipping the closed weekdays.
    pub fn dates(&self, today: Date) -> Vec<Date> {
        use laravel::time::ToSpan;

        (self.min_days_ahead..=self.max_days_ahead)
            .map(|days| today.saturating_add(i64::from(days).days()))
            .filter(|date| !self.closed_weekdays.contains(&date.weekday().to_monday_one_offset()))
            .collect()
    }

    pub fn shipping_for(&self, subtotal: &Decimal) -> Decimal {
        match &self.free_shipping_from {
            Some(threshold) if subtotal >= threshold => Decimal::from(0),
            _ => self.shipping_cost.clone(),
        }
    }

    /// Whether another order still fits in this date's time window. Cancelled orders free their place.
    pub async fn has_room(&self, tenant_id: u64, date: Date, time_start: &str) -> laravel::Result<bool> {
        let Some(capacity) = self.slot_capacity else {
            return Ok(true);
        };
        let taken = Delivery::query()
            .filter(Delivery::delivery_date.eq(date) & Delivery::delivery_time_start.eq(time_start))
            .has_where(
                Delivery::order,
                Order::tenant_id.eq(tenant_id)
                    & Order::status.is_not_in([OrderStatus::Cancelled, OrderStatus::Refunded]),
            )
            .count()
            .await?;

        Ok(taken < u64::try_from(capacity).unwrap_or_default())
    }
}
