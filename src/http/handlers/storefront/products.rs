use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use super::{ensure_open, visible_products};
use crate::http::handlers::catalog::product_images::public_url;
use crate::http::handlers::catalog::products::primary_first;
use crate::models::{Category, Product, ProductVariant, Tenant};

#[laravel::query]
pub struct StoreFilters {
    #[default]
    search: String,
    category: Option<String>,
    #[default]
    featured: bool,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 24]
    #[validate(min_value(1), max_value(48))]
    per_page: u32,
}

#[derive(Serialize)]
pub struct StoreProduct {
    name: String,
    slug: String,
    /// The lowest price among the active variants: "desde S/ 49.90".
    price_from: Option<Decimal>,
    has_price_range: bool,
    in_stock: bool,
    is_featured: bool,
    image_url: Option<String>,
}

pub async fn index(
    tenant: Tenant,
    Query(filters): Query<StoreFilters>,
) -> laravel::Result<Json<Paginator<StoreProduct>>> {
    ensure_open(&tenant)?;

    let mut products = visible_products(&tenant)
        .await?
        .with((
            Product::variants.query(|variants| variants.filter(ProductVariant::is_active.eq(true))),
            Product::images.query(primary_first),
        ))
        .order_by(Product::is_featured.desc())
        .order_by(Product::id.desc());

    let search = filters.search.trim();
    if !search.is_empty() {
        products = products.filter(Product::name.contains(search));
    }

    if filters.featured {
        products = products.filter(Product::is_featured.eq(true));
    }

    if let Some(slug) = filters.category.as_deref().filter(|slug| !slug.is_empty()) {
        products = products.has_where(
            Product::category,
            Category::slug.eq(slug) & Category::is_active.eq(true),
        );
    }

    let page = products
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?;

    let mut image_urls = Vec::with_capacity(page.items().len());
    for product in page.items() {
        image_urls.push(match product.images.first() {
            Some(image) => Some(public_url(&image.image_path).await?),
            None => None,
        });
    }

    let mut image_urls = image_urls.into_iter();
    Ok(Json(
        page.map(|product| store_product(product, image_urls.next().flatten())),
    ))
}

fn store_product(product: Product, image_url: Option<String>) -> StoreProduct {
    let prices: Vec<Decimal> = product
        .variants
        .iter()
        .map(|variant| variant.price_or(&product.base_price))
        .collect();
    let price_from = prices.iter().min().cloned();

    StoreProduct {
        has_price_range: prices.iter().any(|price| Some(price) != price_from.as_ref()),
        in_stock: product.variants.iter().any(|variant| variant.stock_quantity > 0),
        price_from,
        image_url,
        is_featured: product.is_featured,
        name: product.name,
        slug: product.slug,
    }
}
