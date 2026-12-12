use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::carts::{
    CartView, MAX_QUANTITY, cart_view, current_cart, current_or_new_cart, expiry, line_issue, sellable_product_ids,
};
use super::ensure_open;
use crate::models::{Cart, CartItem, Product, ProductVariant, Tenant};

#[laravel::input]
#[validate(anyone)]
pub struct NewCartItem {
    #[validate(required.message("Elige una variante."))]
    variant_id: u64,
    #[validate(
        required.message("Indica la cantidad."),
        min_value(1).message("La cantidad mínima es 1."),
        max_value(99).message("Puedes llevar hasta 99 unidades.")
    )]
    quantity: i32,
}

#[laravel::input]
#[validate(anyone)]
pub struct CartItemChanges {
    #[validate(
        required.message("Indica la cantidad."),
        min_value(1).message("La cantidad mínima es 1."),
        max_value(99).message("Puedes llevar hasta 99 unidades.")
    )]
    quantity: i32,
}

pub async fn store(
    tenant: Tenant,
    session: Session,
    Valid(input): Valid<NewCartItem>,
) -> laravel::Result<Json<CartView>> {
    ensure_open(&tenant)?;

    let variant = ProductVariant::query()
        .filter(ProductVariant::id.eq(input.variant_id) & ProductVariant::tenant_id.eq(tenant.id))
        .first()
        .await?;
    let Some(variant) = variant else {
        invalid!(variant_id => "Elige una variante válida.");
    };

    let cart = current_or_new_cart(&session, &tenant).await?;
    let existing = CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id) & CartItem::variant_id.eq(variant.id))
        .first()
        .await?;
    let quantity = existing.as_ref().map_or(0, |item| item.quantity) + input.quantity;

    ensure_buyable(&tenant, &variant, quantity).await?;
    if quantity > MAX_QUANTITY {
        invalid!(quantity => "Puedes llevar hasta 99 unidades de cada variante.");
    }

    let product = Product::find_or_fail(variant.product_id).await?;
    let unit_price_snapshot = variant.price_or(&product.base_price);

    match existing {
        Some(mut item) => {
            update!(item {
                quantity,
                unit_price_snapshot
            })
            .await?
        }
        None => {
            create!(CartItem {
                cart_id: cart.id,
                product_id: product.id,
                variant_id: variant.id,
                quantity,
                unit_price_snapshot,
            })
            .await?;
        }
    }

    touch(cart).await?;

    let cart = current_cart(&session, &tenant).await?;
    Ok(Json(cart_view(&tenant, cart.as_ref()).await?))
}

pub async fn update(
    tenant: Tenant,
    session: Session,
    mut item: CartItem,
    Valid(input): Valid<CartItemChanges>,
) -> laravel::Result<Json<CartView>> {
    ensure_open(&tenant)?;
    let cart = owning_cart(&session, &tenant, &item).await?;

    let variant = ProductVariant::find_or_fail(item.variant_id).await?;
    ensure_buyable(&tenant, &variant, input.quantity).await?;

    update!(item {
        quantity: input.quantity
    })
    .await?;
    touch(cart).await?;

    let cart = current_cart(&session, &tenant).await?;
    Ok(Json(cart_view(&tenant, cart.as_ref()).await?))
}

pub async fn destroy(tenant: Tenant, session: Session, item: CartItem) -> laravel::Result<Json<CartView>> {
    ensure_open(&tenant)?;
    let cart = owning_cart(&session, &tenant, &item).await?;

    item.delete().await?;
    touch(cart).await?;

    let cart = current_cart(&session, &tenant).await?;
    Ok(Json(cart_view(&tenant, cart.as_ref()).await?))
}

/// The visitor's cart, when it holds the item. Anyone else's item answers 404.
async fn owning_cart(session: &Session, tenant: &Tenant, item: &CartItem) -> laravel::Result<Cart> {
    match current_cart(session, tenant).await? {
        Some(cart) if cart.id == item.cart_id => Ok(cart),
        _ => Err(laravel::abort(404)),
    }
}

async fn ensure_buyable(tenant: &Tenant, variant: &ProductVariant, quantity: i32) -> laravel::Result<()> {
    let sellable = sellable_product_ids(tenant, vec![variant.product_id]).await?;

    if let Some(issue) = line_issue(sellable.contains(&variant.product_id), variant, quantity) {
        invalid!(quantity => issue);
    }

    Ok(())
}

async fn touch(mut cart: Cart) -> laravel::Result<()> {
    update!(cart { expires_at: expiry() }).await?;

    Ok(())
}
