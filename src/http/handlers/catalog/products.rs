use laravel::db::{self, Json as JsonColumn};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use super::categories::StatusFilter;
use super::product_images::{ImageResource, primary_image_url};
use super::product_variants::VariantResource;
use crate::http::tenancy::Tenancy;
use crate::models::{
    Category, InventoryMovement, MovementType, Permission, Product, ProductImage, ProductVariant, StockChange,
};

pub const DEFAULT_VARIANT: &str = "Estándar";

#[laravel::query]
pub struct ProductFilters {
    #[default]
    search: String,
    category_id: Option<u64>,
    status: Option<StatusFilter>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewProduct {
    #[validate(required.message("Ingresa el nombre."), max_length(180))]
    name: String,
    category_id: Option<u64>,
    #[validate(max_length(5000))]
    description: Option<String>,
    #[validate(
        required.message("Ingresa el precio."),
        decimal(0, 2).message("El precio admite hasta 2 decimales."),
        min_value(0).message("El precio no puede ser negativo."),
        max_value(99999999).message("El precio es demasiado alto."),
    )]
    base_price: Decimal,
    #[transform(uppercase)]
    #[validate(max_length(60))]
    sku: Option<String>,
    #[serde(default)]
    is_featured: bool,
    #[validate(
        min_value(0).message("El stock inicial no puede ser negativo."),
        max_value(1000000)
    )]
    initial_stock: Option<i32>,
}

#[laravel::input(fills = Product)]
#[validate(authenticated)]
pub struct ProductChanges {
    #[validate(required.message("Ingresa el nombre."), max_length(180))]
    name: Sometimes<String>,
    category_id: Sometimes<Option<u64>>,
    #[validate(max_length(5000))]
    description: Sometimes<Option<String>>,
    #[validate(
        required.message("Ingresa el precio."),
        decimal(0, 2).message("El precio admite hasta 2 decimales."),
        min_value(0).message("El precio no puede ser negativo."),
        max_value(99999999).message("El precio es demasiado alto."),
    )]
    base_price: Sometimes<Decimal>,
    #[transform(uppercase)]
    #[validate(max_length(60))]
    sku: Sometimes<Option<String>>,
    is_active: Sometimes<bool>,
    is_featured: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct CategorySummary {
    id: u64,
    name: String,
}

#[derive(Serialize)]
pub struct ProductListItem {
    id: u64,
    name: String,
    slug: String,
    sku: Option<String>,
    category: Option<CategorySummary>,
    base_price: Decimal,
    is_active: bool,
    is_featured: bool,
    variants_count: u64,
    stock_total: i64,
    image_url: Option<String>,
    updated_at: Timestamp,
}

#[derive(Serialize)]
pub struct ProductDetail {
    id: u64,
    name: String,
    slug: String,
    description: Option<String>,
    category_id: Option<u64>,
    base_price: Decimal,
    sku: Option<String>,
    is_active: bool,
    is_featured: bool,
    variants: Vec<VariantResource>,
    images: Vec<ImageResource>,
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<ProductFilters>,
) -> laravel::Result<Json<Paginator<ProductListItem>>> {
    tenancy.authorize(Permission::ViewCatalog)?;

    let mut products = Product::query()
        .with((Product::category, Product::images.query(primary_first)))
        .with_count(Product::variants)
        .with_sum(Product::variants, ProductVariant::stock_quantity)
        .filter(Product::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Product::id.desc());

    let search = filters.search.trim();
    if !search.is_empty() {
        products = products.filter(Product::name.contains(search) | Product::sku.contains(search));
    }

    if let Some(category_id) = filters.category_id {
        products = products.filter(Product::category_id.eq(category_id));
    }

    if let Some(status) = filters.status {
        products = products.filter(Product::is_active.eq(status == StatusFilter::Active));
    }

    let page = products
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?;

    let mut image_urls = Vec::with_capacity(page.items().len());
    for product in page.items() {
        image_urls.push(primary_image_url(&product.images).await?);
    }

    let mut image_urls = image_urls.into_iter();
    Ok(Json(
        page.map(|product| list_item(product, image_urls.next().flatten())),
    ))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewProduct>,
) -> laravel::Result<(StatusCode, Json<ProductDetail>)> {
    tenancy.authorize(Permission::ManageCatalog)?;

    let tenant_id = tenancy.tenant_id();
    ensure_category(tenant_id, input.category_id).await?;
    ensure_unique_sku(tenant_id, input.sku.as_deref(), None).await?;

    let product = db::transaction(async |_| {
        let product = create!(Product {
            tenant_id,
            slug: Product::unique_slug(tenant_id, &input.name).await?,
            name: input.name.trim(),
            category_id: input.category_id,
            description: input.description.as_deref(),
            base_price: &input.base_price,
            sku: input.sku.as_deref(),
            is_featured: input.is_featured,
        })
        .await?;

        let attributes = JsonColumn(Vec::new());
        let variant = create!(ProductVariant {
            tenant_id,
            product_id: product.id,
            name: DEFAULT_VARIANT,
            price: None::<Decimal>,
            attributes,
        })
        .await?;

        if let Some(quantity) = input.initial_stock.filter(|quantity| *quantity > 0) {
            InventoryMovement::record(
                variant.id,
                StockChange {
                    reference: None,
                    movement_type: MovementType::In,
                    quantity,
                    notes: Some("Stock inicial".to_string()),
                    created_by: Some(tenancy.user.id),
                },
            )
            .await?;
        }

        Ok(product)
    })
    .await?;

    Ok((StatusCode::CREATED, Json(detail(product.id).await?)))
}

pub async fn show(tenancy: Tenancy, product: Product) -> laravel::Result<Json<ProductDetail>> {
    tenancy.ensure_owns(product.tenant_id)?;
    tenancy.authorize(Permission::ViewCatalog)?;

    Ok(Json(detail(product.id).await?))
}

pub async fn update(
    tenancy: Tenancy,
    mut product: Product,
    Valid(input): Valid<ProductChanges>,
) -> laravel::Result<Json<ProductDetail>> {
    tenancy.ensure_owns(product.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    if let Some(category_id) = input.category_id.present() {
        ensure_category(product.tenant_id, *category_id).await?;
    }

    if let Some(sku) = input.sku.present() {
        ensure_unique_sku(product.tenant_id, sku.as_deref(), Some(product.id)).await?;
    }

    update!(product { ..input }).await?;

    Ok(Json(detail(product.id).await?))
}

pub async fn detail(id: u64) -> laravel::Result<ProductDetail> {
    let product = Product::query()
        .with((
            Product::variants.query(|variants| variants.order_by(ProductVariant::id)),
            Product::images.query(primary_first),
        ))
        .find_or_fail(id)
        .await?;

    let mut images = Vec::with_capacity(product.images.len());
    for image in product.images.iter() {
        images.push(ImageResource::from_model(image).await?);
    }

    Ok(ProductDetail {
        id: product.id,
        variants: product
            .variants
            .iter()
            .map(|variant| VariantResource::new(variant, &product.base_price))
            .collect(),
        images,
        name: product.name,
        slug: product.slug,
        description: product.description,
        category_id: product.category_id,
        base_price: product.base_price,
        sku: product.sku,
        is_active: product.is_active,
        is_featured: product.is_featured,
    })
}

/// Orders a product's images with the primary one first, then as the admin sorted them.
pub fn primary_first(images: db::Builder<ProductImage>) -> db::Builder<ProductImage> {
    images
        .order_by(ProductImage::is_primary.desc())
        .order_by(ProductImage::sort_order)
        .order_by(ProductImage::id)
}

fn list_item(product: Product, image_url: Option<String>) -> ProductListItem {
    ProductListItem {
        id: product.id,
        category: product.category.as_ref().map(|category| CategorySummary {
            id: category.id,
            name: category.name.clone(),
        }),
        variants_count: product.variants.count(),
        stock_total: product.variants.sum(ProductVariant::stock_quantity),
        image_url,
        name: product.name,
        slug: product.slug,
        sku: product.sku,
        base_price: product.base_price,
        is_active: product.is_active,
        is_featured: product.is_featured,
        updated_at: product.updated_at,
    }
}

async fn ensure_category(tenant_id: u64, category_id: Option<u64>) -> laravel::Result<()> {
    let Some(category_id) = category_id else {
        return Ok(());
    };

    let exists = Category::query()
        .filter(Category::id.eq(category_id) & Category::tenant_id.eq(tenant_id))
        .exists()
        .await?;

    if !exists {
        invalid!(category_id => "Elige una categoría válida.");
    }

    Ok(())
}

async fn ensure_unique_sku(tenant_id: u64, sku: Option<&str>, except: Option<u64>) -> laravel::Result<()> {
    let Some(sku) = sku.filter(|sku| !sku.is_empty()) else {
        return Ok(());
    };

    let mut query = Product::query().filter(Product::tenant_id.eq(tenant_id) & Product::sku.eq(sku));
    if let Some(id) = except {
        query = query.filter(Product::id.ne(id));
    }

    if query.exists().await? {
        invalid!(sku => "Ese SKU ya está en uso.");
    }

    Ok(())
}
