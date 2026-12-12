use laravel::db::{self, Json as JsonColumn};
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{
    InventoryMovement, MovementType, Permission, Product, ProductVariant, StockChange, VariantAttribute,
};

#[laravel::input]
#[validate(authenticated)]
pub struct NewVariant {
    #[validate(required.message("Ingresa el nombre de la variante."), max_length(120))]
    name: String,
    #[transform(uppercase)]
    #[validate(max_length(60))]
    sku: Option<String>,
    #[validate(
        decimal(0, 2).message("El precio admite hasta 2 decimales."),
        min_value(0).message("El precio no puede ser negativo."),
        max_value(99999999).message("El precio es demasiado alto."),
    )]
    price: Option<Decimal>,
    #[serde(default)]
    #[validate(max_items(10))]
    attributes: Vec<VariantAttribute>,
    #[validate(
        min_value(0).message("El stock inicial no puede ser negativo."),
        max_value(1000000)
    )]
    initial_stock: Option<i32>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct VariantChanges {
    #[validate(required.message("Ingresa el nombre de la variante."), max_length(120))]
    name: Sometimes<String>,
    #[transform(uppercase)]
    #[validate(max_length(60))]
    sku: Sometimes<Option<String>>,
    #[validate(
        decimal(0, 2).message("El precio admite hasta 2 decimales."),
        min_value(0).message("El precio no puede ser negativo."),
        max_value(99999999).message("El precio es demasiado alto."),
    )]
    price: Sometimes<Option<Decimal>>,
    #[validate(max_items(10))]
    attributes: Sometimes<Vec<VariantAttribute>>,
    is_active: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct VariantResource {
    id: u64,
    name: String,
    sku: Option<String>,
    price: Option<Decimal>,
    /// What a customer pays: the variant's own price, or the product's base price.
    final_price: Decimal,
    stock_quantity: i32,
    attributes: Vec<VariantAttribute>,
    is_active: bool,
}

impl VariantResource {
    pub fn new(variant: &ProductVariant, base_price: &Decimal) -> Self {
        Self {
            id: variant.id,
            name: variant.name.clone(),
            sku: variant.sku.clone(),
            price: variant.price.clone(),
            final_price: variant.price_or(base_price),
            stock_quantity: variant.stock_quantity,
            attributes: variant.attributes.0.clone(),
            is_active: variant.is_active,
        }
    }
}

pub async fn store(
    tenancy: Tenancy,
    product: Product,
    Valid(input): Valid<NewVariant>,
) -> laravel::Result<(StatusCode, Json<VariantResource>)> {
    tenancy.ensure_owns(product.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;
    ensure_unique_sku(product.tenant_id, input.sku.as_deref(), None).await?;

    let variant = db::transaction(async |_| {
        let attributes = JsonColumn(input.attributes.clone());
        let variant = create!(ProductVariant {
            tenant_id: product.tenant_id,
            product_id: product.id,
            name: input.name.trim(),
            sku: input.sku.as_deref(),
            price: input.price.clone(),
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

        Ok(variant)
    })
    .await?;

    let variant = ProductVariant::find_or_fail(variant.id).await?;

    Ok((
        StatusCode::CREATED,
        Json(VariantResource::new(&variant, &product.base_price)),
    ))
}

pub async fn update(
    tenancy: Tenancy,
    mut variant: ProductVariant,
    Valid(input): Valid<VariantChanges>,
) -> laravel::Result<Json<VariantResource>> {
    tenancy.ensure_owns(variant.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    if let Some(sku) = input.sku.present() {
        ensure_unique_sku(variant.tenant_id, sku.as_deref(), Some(variant.id)).await?;
    }

    if let Some(name) = input.name.present() {
        update!(variant { name: name.trim() }).await?;
    }
    if let Some(sku) = input.sku.present() {
        update!(variant { sku: sku.as_deref() }).await?;
    }
    if let Some(price) = input.price.present() {
        update!(variant { price: price.clone() }).await?;
    }
    if let Some(attributes) = input.attributes.present() {
        let attributes = JsonColumn(attributes.clone());
        update!(variant { attributes }).await?;
    }
    if let Some(is_active) = input.is_active.present() {
        update!(variant { is_active: *is_active }).await?;
    }

    let product = Product::find_or_fail(variant.product_id).await?;

    Ok(Json(VariantResource::new(&variant, &product.base_price)))
}

async fn ensure_unique_sku(tenant_id: u64, sku: Option<&str>, except: Option<u64>) -> laravel::Result<()> {
    let Some(sku) = sku.filter(|sku| !sku.is_empty()) else {
        return Ok(());
    };

    let mut query =
        ProductVariant::query().filter(ProductVariant::tenant_id.eq(tenant_id) & ProductVariant::sku.eq(sku));
    if let Some(id) = except {
        query = query.filter(ProductVariant::id.ne(id));
    }

    if query.exists().await? {
        invalid!(sku => "Ese SKU ya está en uso en otra variante.");
    }

    Ok(())
}
