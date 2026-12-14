use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use super::carts::{current_cart, forget_cart, line_issue, sellable_product_ids};
use super::checkout_pages::delivery_dates;
use super::ensure_open;
use crate::mail::OrderPlaced;
use crate::models::{
    CartItem, CartStatus, ContactSource, Customer, Delivery, DeliveryStatus, DocumentType, Order, OrderItem,
    OrderStatus, OrderStatusChange, PaymentStatus, Product, ProductVariant, RESERVATION_MINUTES, ReceiptType, Tenant,
    new_tracking_code, tracking_code_hash,
};
use crate::payments::culqi;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DeliverySlot {
    Morning,
    Afternoon,
    Evening,
}

impl DeliverySlot {
    pub const ALL: [DeliverySlot; 3] = [Self::Morning, Self::Afternoon, Self::Evening];

    pub fn window(self) -> (&'static str, &'static str) {
        match self {
            Self::Morning => ("09:00", "13:00"),
            Self::Afternoon => ("14:00", "18:00"),
            Self::Evening => ("18:00", "21:00"),
        }
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct NewOrder {
    #[validate(required.message("Elige boleta o factura."))]
    receipt_type: ReceiptType,
    #[validate(required.message("Ingresa tus nombres."), max_length(80))]
    first_name: String,
    #[validate(required.message("Ingresa tus apellidos."), max_length(80))]
    last_name: String,
    #[validate(
        required_if(receipt_type, "boleta").message("Elige el tipo de documento."),
        one_of("dni", "ce", "passport").message("Elige DNI, carné de extranjería o pasaporte.")
    )]
    document_type: Option<DocumentType>,
    #[transform(uppercase)]
    #[validate(
        required_if(receipt_type, "boleta").message("Ingresa tu número de documento."),
        max_length(12)
    )]
    document_number: Option<String>,
    #[validate(
        required_if(receipt_type, "factura").message("Ingresa el RUC."),
        regex(r"\A(10|15|17|20)[0-9]{9}\z").message("El RUC debe tener 11 dígitos y empezar con 10, 15, 17 o 20.")
    )]
    ruc: Option<String>,
    #[validate(
        required_if(receipt_type, "factura").message("Ingresa la razón social."),
        max_length(200)
    )]
    business_name: Option<String>,
    #[transform(lowercase)]
    #[validate(
        required.message("Ingresa tu correo."),
        email.message("Ingresa un correo válido."),
        max_length(160)
    )]
    email: String,
    #[validate(
        required.message("Ingresa tu teléfono o WhatsApp."),
        regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido, por ejemplo 987 654 321.")
    )]
    phone: String,
    delivery: DeliveryDetails,
    #[validate(max_length(500))]
    notes: Option<String>,
    /// The total the visitor saw. If prices moved since, the order is not placed.
    #[validate(required)]
    expected_total: Decimal,
}

#[laravel::input]
pub struct DeliveryDetails {
    #[validate(required.message("Elige la fecha de entrega."))]
    date: Date,
    #[validate(required.message("Elige un horario de entrega."))]
    slot: DeliverySlot,
    #[validate(max_length(160))]
    recipient_name: Option<String>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido."))]
    recipient_phone: Option<String>,
    #[validate(
        required.message("Ingresa la dirección de entrega."),
        max_length(255)
    )]
    address: String,
    #[validate(max_length(255))]
    reference: Option<String>,
    #[validate(required.message("Ingresa el distrito."), max_length(80))]
    district: String,
    #[validate(max_length(80))]
    province: Option<String>,
    #[validate(max_length(80))]
    department: Option<String>,
    #[validate(
        required_with(longitude),
        min_value(-90).message("Latitud fuera de rango."),
        max_value(90).message("Latitud fuera de rango.")
    )]
    latitude: Option<Decimal>,
    #[validate(
        required_with(latitude),
        min_value(-180).message("Longitud fuera de rango."),
        max_value(180).message("Longitud fuera de rango.")
    )]
    longitude: Option<Decimal>,
    #[validate(
        url("https").message("Pega un enlace de Google Maps."),
        max_length(500)
    )]
    maps_url: Option<String>,
}

#[derive(Serialize)]
pub struct PlacedOrder {
    id: u64,
    order_number: String,
    /// Shown once: only its hash is stored.
    tracking_code: String,
    grand_total: Decimal,
    /// When online payment is on, how long the customer has to pay before the stock goes back.
    pay_before: Option<laravel::time::Timestamp>,
}

/// One cart line priced and checked against the locked variant.
struct PricedLine {
    product: Product,
    variant: ProductVariant,
    quantity: i32,
    unit_price: Decimal,
    line_total: Decimal,
}

pub async fn store(
    tenant: Tenant,
    session: Session,
    Valid(input): Valid<NewOrder>,
) -> laravel::Result<(StatusCode, Json<PlacedOrder>)> {
    ensure_open(&tenant)?;

    let Some(cart) = current_cart(&session, &tenant).await? else {
        invalid!(cart => "Tu carrito está vacío.");
    };

    let (document_type, document_number, billing_name) = billing_identity(&input)?;
    let delivery = &input.delivery;

    let (rules, dates) = delivery_dates(&tenant).await?;
    if !dates.contains(&delivery.date) {
        invalid!("delivery.date" => "Elige una de las fechas de entrega disponibles.");
    }

    let maps_url = delivery
        .maps_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty());
    if let Some(url) = maps_url
        && !is_google_maps_url(url)
    {
        invalid!("delivery.maps_url" => "El enlace debe ser de Google Maps.");
    }
    let (latitude, longitude) = match (&delivery.latitude, &delivery.longitude) {
        (Some(latitude), Some(longitude)) => (Some(latitude.clone()), Some(longitude.clone())),
        _ => maps_url
            .and_then(coordinates_from_maps_url)
            .map_or((None, None), |(latitude, longitude)| (Some(latitude), Some(longitude))),
    };

    let pays_online = culqi::is_enabled();
    let full_name = format!("{} {}", input.first_name.trim(), input.last_name.trim());

    let (order, tracking_code) = db::transaction(async |_| {
        // Serializes this store's checkouts, so order numbers never repeat or skip.
        Tenant::query()
            .filter(Tenant::id.eq(tenant.id))
            .lock_for_update()
            .first()
            .await?;

        let (time_start, time_end) = delivery.slot.window();
        // Checked under the store's lock, so two customers never take the last place together.
        if !rules.has_room(tenant.id, delivery.date, time_start).await? {
            invalid!("delivery.slot" => "Ese horario ya está completo. Elige otro horario o fecha.");
        }

        let lines = priced_lines(&tenant, cart.id).await?;
        let subtotal: Decimal = lines.iter().map(|line| line.line_total.clone()).sum();
        let shipping_total = rules.shipping_for(&subtotal);
        let grand_total = subtotal.clone() + shipping_total.clone();

        if grand_total != input.expected_total {
            invalid!(expected_total => "Los precios de tu carrito cambiaron. Revísalo antes de confirmar.");
        }

        let customer = find_or_register_customer(&tenant, &input, document_type, &document_number).await?;
        let sequence = next_sequence(&tenant).await?;
        let zero = Decimal::from(0);
        let (tracking_code, tracking_code_hash) = unused_tracking_code(new_tracking_code()?).await?;
        let reservation_expires_at =
            pays_online.then(|| laravel::now().plus(RESERVATION_MINUTES.minutes()).timestamp());

        let order = create!(Order {
            tenant_id: tenant.id,
            sequence,
            order_number: format!("P-{sequence:06}"),
            tracking_code_hash,
            customer_id: customer.id,
            status: OrderStatus::PendingPayment,
            payment_status: PaymentStatus::Pending,
            receipt_type: input.receipt_type,
            billing_document_type: document_type,
            billing_document_number: &document_number,
            billing_name: &billing_name,
            contact_email: &input.email,
            contact_phone: input.phone.trim(),
            subtotal: subtotal.clone(),
            discount_total: zero.clone(),
            tax_total: zero.clone(),
            shipping_total,
            grand_total,
            currency: "PEN",
            customer_notes: input.notes.as_deref(),
            reservation_expires_at,
        })
        .await?;
        OrderStatusChange::record(
            &order,
            None,
            OrderStatus::PendingPayment,
            Some("Pedido hecho en la tienda."),
            None,
        )
        .await?;

        for line in &lines {
            create!(OrderItem {
                order_id: order.id,
                product_id: line.product.id,
                variant_id: Some(line.variant.id),
                product_name_snapshot: &line.product.name,
                variant_name_snapshot: &line.variant.name,
                sku_snapshot: line.variant.sku.as_deref().or(line.product.sku.as_deref()),
                quantity: line.quantity,
                unit_price: line.unit_price.clone(),
                discount_amount: zero.clone(),
                tax_amount: zero.clone(),
                line_total: line.line_total.clone(),
            })
            .await?;
        }

        let reserved: Vec<(u64, i32)> = lines.iter().map(|line| (line.variant.id, line.quantity)).collect();
        order.reserve_stock(&reserved).await?;

        create!(Delivery {
            order_id: order.id,
            delivery_date: delivery.date,
            delivery_time_start: time_start,
            delivery_time_end: time_end,
            recipient_name: delivery.recipient_name.as_deref().unwrap_or(&full_name),
            recipient_phone: delivery.recipient_phone.as_deref().unwrap_or(&input.phone).trim(),
            address_text: delivery.address.trim(),
            reference: delivery.reference.as_deref(),
            district: delivery.district.trim(),
            province: delivery.province.as_deref().unwrap_or("Lima"),
            department: delivery.department.as_deref().unwrap_or("Lima"),
            latitude: latitude.clone(),
            longitude: longitude.clone(),
            google_maps_url: maps_url,
            delivery_status: DeliveryStatus::Pending,
        })
        .await?;

        let mut cart = cart.clone();
        update!(cart {
            status: CartStatus::Converted,
            customer_id: Some(customer.id),
        })
        .await?;

        Ok((order, tracking_code))
    })
    .await?;

    forget_cart(&session, &tenant);
    remember_placed_order(&session, order.id);

    mail::to(order.contact_email.as_str())
        .queue(OrderPlaced::new(&order, &tracking_code, pays_online).await?)
        .await?;

    Ok((
        StatusCode::CREATED,
        Json(PlacedOrder {
            id: order.id,
            order_number: order.order_number,
            tracking_code,
            grand_total: order.grand_total,
            pay_before: order.reservation_expires_at,
        }),
    ))
}

const PLACED_ORDERS: &str = "store_placed_orders";

/// Orders this browser placed: only they may be paid from it.
fn remember_placed_order(session: &Session, order_id: u64) {
    let mut placed: Vec<u64> = session.get(PLACED_ORDERS).unwrap_or_default();
    placed.push(order_id);
    // Enough for a visitor's recent orders without growing the session forever.
    let keep_from = placed.len().saturating_sub(10);
    session.put(PLACED_ORDERS, &placed[keep_from..]);
}

pub fn placed_in_this_session(session: &Session, order_id: u64) -> bool {
    session
        .get::<Vec<u64>>(PLACED_ORDERS)
        .is_some_and(|placed| placed.contains(&order_id))
}

/// The document the receipt is issued to, and the name on it.
fn billing_identity(input: &NewOrder) -> laravel::Result<(DocumentType, String, String)> {
    if input.receipt_type == ReceiptType::Factura {
        let ruc = input.ruc.clone().unwrap_or_default();
        let business_name = input.business_name.as_deref().unwrap_or_default().trim().to_string();

        return Ok((DocumentType::Ruc, ruc, business_name));
    }

    let document_type = input.document_type.unwrap_or(DocumentType::Dni);
    let number = input.document_number.as_deref().unwrap_or_default().trim().to_string();
    if let Some(message) = document_type.number_error(&number) {
        invalid!(document_number => message);
    }

    let name = format!("{} {}", input.first_name.trim(), input.last_name.trim());
    Ok((document_type, number, name))
}

/// Prices every cart line at today's price, locking its variant and checking it can still be sold.
async fn priced_lines(tenant: &Tenant, cart_id: u64) -> laravel::Result<Vec<PricedLine>> {
    // Locking in variant order keeps two checkouts of the same products from deadlocking.
    let items = CartItem::query()
        .filter(CartItem::cart_id.eq(cart_id))
        .with(CartItem::product)
        .order_by(CartItem::variant_id)
        .get()
        .await?;

    if items.is_empty() {
        invalid!(cart => "Tu carrito está vacío.");
    }

    let sellable = sellable_product_ids(tenant, items.iter().map(|item| item.product_id).collect()).await?;
    let mut lines = Vec::with_capacity(items.len());

    for item in items {
        let variant = ProductVariant::query()
            .filter(ProductVariant::id.eq(item.variant_id))
            .lock_for_update()
            .first()
            .await?
            .or_abort(404)?;
        let product = Product::clone(&item.product);

        if let Some(issue) = line_issue(sellable.contains(&product.id), &variant, item.quantity) {
            invalid!(cart => format!("{} ({}): {issue}", product.name, variant.name));
        }

        let unit_price = variant.price_or(&product.base_price);
        lines.push(PricedLine {
            line_total: unit_price.clone() * Decimal::from(item.quantity),
            unit_price,
            quantity: item.quantity,
            product,
            variant,
        });
    }

    Ok(lines)
}

/// The store's customer with this document, registering them on their first purchase. An existing
/// record is left as it is: a public form shouldn't overwrite what the team curated.
async fn find_or_register_customer(
    tenant: &Tenant,
    input: &NewOrder,
    document_type: DocumentType,
    document_number: &str,
) -> laravel::Result<Customer> {
    let existing = Customer::query()
        .filter(
            Customer::tenant_id.eq(tenant.id)
                & Customer::document_type.eq(document_type)
                & Customer::document_number.eq(document_number),
        )
        .first()
        .await?;

    if let Some(customer) = existing {
        return Ok(customer);
    }

    create!(Customer {
        tenant_id: tenant.id,
        document_type,
        document_number,
        first_name: Some(input.first_name.trim()),
        last_name: Some(input.last_name.trim()),
        business_name: input.business_name.as_deref().map(str::trim),
        email: Some(input.email.as_str()),
        phone: Some(input.phone.trim()),
        whatsapp_phone: Some(input.phone.trim()),
        source: ContactSource::TiendaOnline,
    })
    .await
}

async fn next_sequence(tenant: &Tenant) -> laravel::Result<u32> {
    let last = Order::query()
        .filter(Order::tenant_id.eq(tenant.id))
        .order_by(Order::sequence.desc())
        .first()
        .await?;

    Ok(last.map_or(1, |order| order.sequence + 1))
}

/// A code no other order uses, with its hash, drawing again in the unlikely case it's taken.
pub async fn unused_tracking_code(first_code: String) -> laravel::Result<(String, String)> {
    let mut code = first_code;

    for _ in 0..5 {
        let hash = tracking_code_hash(&code)?;
        let taken = Order::query()
            .filter(Order::tracking_code_hash.eq(&hash))
            .exists()
            .await?;

        if !taken {
            return Ok((code, hash));
        }

        code = new_tracking_code()?;
    }

    Err(laravel::Error::msg("could not draw an unused tracking code"))
}

fn is_google_maps_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    let domain = host
        .strip_prefix("www.")
        .or_else(|| host.strip_prefix("maps."))
        .unwrap_or(&host);

    host == "maps.app.goo.gl" || ["goo.gl", "google.com", "google.com.pe", "google.pe"].contains(&domain)
}

/// Coordinates written in a Google Maps link, such as `…/@-12.0464,-77.0428,17z` or `?q=-12.04,-77.04`.
/// Short links (`maps.app.goo.gl`) carry none; the address text stays the main source.
pub fn coordinates_from_maps_url(url: &str) -> Option<(Decimal, Decimal)> {
    let url = url.replace("%2C", ",").replace("%2c", ",");

    ["@", "q=", "query=", "ll="].iter().find_map(|marker| {
        let start = url.find(marker)? + marker.len();
        let mut parts = url[start..].splitn(3, ',');
        let latitude: Decimal = number_prefix(parts.next()?).parse().ok()?;
        let longitude: Decimal = number_prefix(parts.next()?).parse().ok()?;

        let in_range = |value: &Decimal, limit: i32| value.abs() <= Decimal::from(limit);
        (in_range(&latitude, 90) && in_range(&longitude, 180)).then(|| (latitude.round(7), longitude.round(7)))
    })
}

fn number_prefix(text: &str) -> &str {
    let end = text
        .find(|character: char| !(character.is_ascii_digit() || character == '.' || character == '-'))
        .unwrap_or(text.len());

    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_coordinates_from_maps_links() {
        let (latitude, longitude) =
            coordinates_from_maps_url("https://www.google.com/maps/place/Lima/@-12.0463731,-77.042754,17z").unwrap();
        assert_eq!(latitude, "-12.0463731".parse().unwrap());
        assert_eq!(longitude, "-77.042754".parse().unwrap());

        assert!(coordinates_from_maps_url("https://maps.google.com/?q=-12.1%2C-77.03").is_some());
        assert!(coordinates_from_maps_url("https://maps.app.goo.gl/AbCdEf").is_none());
        assert!(coordinates_from_maps_url("https://www.google.com/maps/@99.0,-77.0,17z").is_none());
    }

    #[test]
    fn accepts_only_google_maps_hosts() {
        assert!(is_google_maps_url("https://maps.app.goo.gl/AbCdEf"));
        assert!(is_google_maps_url("https://www.google.com.pe/maps/place/x"));
        assert!(is_google_maps_url("https://maps.google.com/?q=-12.1,-77.0"));
        assert!(!is_google_maps_url("https://google.evil.com.attacker.io/maps"));
        assert!(!is_google_maps_url("https://evil.com/?q=google.com"));
    }
}
