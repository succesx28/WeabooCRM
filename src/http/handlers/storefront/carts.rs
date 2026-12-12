use std::collections::HashSet;

use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::Serialize;

use super::{ensure_open, visible_products};
use crate::http::handlers::catalog::product_images::public_url;
use crate::http::handlers::catalog::products::primary_first;
use crate::models::{Cart, CartItem, CartStatus, Product, ProductVariant, Tenant, VariantAttribute};

/// Units of one variant a single cart may hold.
pub const MAX_QUANTITY: i32 = 99;

#[derive(Serialize)]
pub struct CartView {
    items: Vec<CartLine>,
    item_count: i32,
    subtotal: Decimal,
    /// Whether any line can't be bought as it is: the checkout stays closed until it's fixed.
    has_issues: bool,
}

#[derive(Serialize)]
pub struct CartLine {
    id: u64,
    product_name: String,
    product_slug: String,
    variant_name: String,
    attributes: Vec<VariantAttribute>,
    quantity: i32,
    unit_price: Decimal,
    line_total: Decimal,
    available: i32,
    image_url: Option<String>,
    issue: Option<String>,
}

pub async fn show(tenant: Tenant, session: Session) -> laravel::Result<Json<CartView>> {
    ensure_open(&tenant)?;

    let cart = current_cart(&session, &tenant).await?;

    Ok(Json(cart_view(&tenant, cart.as_ref()).await?))
}

fn session_key(tenant: &Tenant) -> String {
    format!("store_carts.t{}", tenant.id)
}

/// The visitor's open cart in this store, if the session points at one.
pub async fn current_cart(session: &Session, tenant: &Tenant) -> laravel::Result<Option<Cart>> {
    let Some(token) = session.get::<String>(&session_key(tenant)) else {
        return Ok(None);
    };

    Cart::query()
        .filter(
            Cart::session_token_hash.eq(Cart::token_hash(&token))
                & Cart::tenant_id.eq(tenant.id)
                & Cart::status.eq(CartStatus::Active)
                & Cart::expires_at.gt(laravel::now().timestamp()),
        )
        .first()
        .await
}

pub async fn current_or_new_cart(session: &Session, tenant: &Tenant) -> laravel::Result<Cart> {
    if let Some(cart) = current_cart(session, tenant).await? {
        return Ok(cart);
    }

    let token = laravel::str::random(40);
    let cart = create!(Cart {
        tenant_id: tenant.id,
        session_token_hash: Cart::token_hash(&token),
        status: CartStatus::Active,
        expires_at: expiry(),
    })
    .await?;
    session.put(&session_key(tenant), token);

    Ok(cart)
}

pub fn forget_cart(session: &Session, tenant: &Tenant) {
    session.forget(&session_key(tenant));
}

/// Carts live a week past their last change.
pub fn expiry() -> laravel::time::Timestamp {
    laravel::now().plus(7.days()).timestamp()
}

/// IDs of the products this store still sells, among the given ones.
pub async fn sellable_product_ids(tenant: &Tenant, product_ids: Vec<u64>) -> laravel::Result<HashSet<u64>> {
    if product_ids.is_empty() {
        return Ok(HashSet::new());
    }

    Ok(visible_products(tenant)
        .await?
        .filter(Product::id.is_in(product_ids))
        .get()
        .await?
        .into_iter()
        .map(|product| product.id)
        .collect())
}

/// Why a line can't be bought as it stands, if it can't.
pub fn line_issue(sellable: bool, variant: &ProductVariant, quantity: i32) -> Option<String> {
    if !sellable || !variant.is_active {
        Some("Este producto ya no está disponible.".into())
    } else if variant.stock_quantity <= 0 {
        Some("Agotado.".into())
    } else if variant.stock_quantity == 1 && quantity > 1 {
        Some("Solo queda 1 unidad.".into())
    } else if variant.stock_quantity < quantity {
        Some(format!("Solo quedan {} unidades.", variant.stock_quantity))
    } else {
        None
    }
}

/// The cart with current prices and stock, so the visitor sees what checkout will charge.
pub async fn cart_view(tenant: &Tenant, cart: Option<&Cart>) -> laravel::Result<CartView> {
    let items = match cart {
        Some(cart) => {
            CartItem::query()
                .filter(CartItem::cart_id.eq(cart.id))
                .with((
                    CartItem::product.query(|products| products.with(Product::images.query(primary_first))),
                    CartItem::variant,
                ))
                .order_by(CartItem::id)
                .get()
                .await?
        }
        None => Vec::new(),
    };

    let sellable = sellable_product_ids(tenant, items.iter().map(|item| item.product_id).collect()).await?;

    let mut lines = Vec::with_capacity(items.len());
    for item in items {
        let product = &item.product;
        let variant = &item.variant;
        let unit_price = variant.price_or(&product.base_price);
        let image_url = match product.images.first() {
            Some(image) => Some(public_url(&image.image_path).await?),
            None => None,
        };

        lines.push(CartLine {
            id: item.id,
            product_name: product.name.clone(),
            product_slug: product.slug.clone(),
            variant_name: variant.name.clone(),
            attributes: variant.attributes.0.clone(),
            quantity: item.quantity,
            line_total: unit_price.clone() * Decimal::from(item.quantity),
            unit_price,
            available: variant.stock_quantity.max(0),
            image_url,
            issue: line_issue(sellable.contains(&product.id), variant, item.quantity),
        });
    }

    Ok(CartView {
        item_count: lines.iter().map(|line| line.quantity).sum(),
        subtotal: lines.iter().map(|line| line.line_total.clone()).sum(),
        has_issues: lines.iter().any(|line| line.issue.is_some()),
        items: lines,
    })
}
