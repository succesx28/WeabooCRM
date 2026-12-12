use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde::Serialize;

use super::home::StoreCategory;
use super::{ensure_open, visible_products};
use crate::http::handlers::catalog::product_images::public_url;
use crate::http::handlers::catalog::products::primary_first;
use crate::models::{Product, ProductVariant, Tenant, VariantAttribute};

#[derive(Serialize)]
pub struct StoreVariant {
    id: u64,
    name: String,
    price: Decimal,
    stock_quantity: i32,
    attributes: Vec<VariantAttribute>,
}

#[derive(Serialize)]
pub struct StoreProductDetail {
    name: String,
    slug: String,
    description: Option<String>,
    category: Option<StoreCategory>,
    variants: Vec<StoreVariant>,
    images: Vec<StoreImage>,
}

#[derive(Serialize)]
pub struct StoreImage {
    url: String,
    variant_id: Option<u64>,
}

pub async fn show(tenant: Tenant, product: Product) -> laravel::Result<Page> {
    ensure_open(&tenant)?;

    let product = visible_products(&tenant)
        .await?
        .with((
            Product::category,
            Product::variants.query(|variants| {
                variants
                    .filter(ProductVariant::is_active.eq(true))
                    .order_by(ProductVariant::id)
            }),
            Product::images.query(primary_first),
        ))
        .filter(Product::id.eq(product.id))
        .first()
        .await?
        .or_abort(404)?;

    let mut images = Vec::with_capacity(product.images.len());
    for image in product.images.iter() {
        images.push(StoreImage {
            url: public_url(&image.image_path).await?,
            variant_id: image.variant_id,
        });
    }

    let variants: Vec<StoreVariant> = product
        .variants
        .iter()
        .map(|variant| StoreVariant {
            id: variant.id,
            name: variant.name.clone(),
            price: variant.price_or(&product.base_price),
            stock_quantity: variant.stock_quantity,
            attributes: variant.attributes.0.clone(),
        })
        .collect();

    let category = product.category.as_ref().map(|category| StoreCategory {
        name: category.name.clone(),
        slug: category.slug.clone(),
    });

    Ok(inertia::render(
        "store/Product",
        props! {
            store => props! { name => tenant.name, slug => tenant.slug },
            product => StoreProductDetail {
                name: product.name,
                slug: product.slug,
                description: product.description,
                category,
                variants,
                images,
            },
        },
    ))
}
