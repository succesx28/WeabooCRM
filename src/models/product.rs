use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Category, InventoryMovement, Tenant};

#[model]
pub struct Product {
    pub id: u64,
    pub tenant_id: u64,
    pub category_id: Option<u64>,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub base_price: Decimal,
    pub sku: Option<String>,
    #[default]
    pub is_active: bool,
    #[default]
    pub is_featured: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub category: BelongsTo<Option<Category>>,
    #[has_many]
    pub variants: HasMany<ProductVariant>,
    #[has_many]
    pub images: HasMany<ProductImage>,
}

impl Product {
    /// A URL slug from the name, numbered when the tenant already uses it.
    pub async fn unique_slug(tenant_id: u64, name: &str) -> laravel::Result<String> {
        let base = slug_or(name, "producto");
        let mut candidate = base.clone();

        for number in 2.. {
            let taken = Product::query()
                .filter(Product::tenant_id.eq(tenant_id) & Product::slug.eq(&candidate))
                .exists()
                .await?;

            if !taken {
                break;
            }

            candidate = format!("{base}-{number}");
        }

        Ok(candidate)
    }
}

/// An ASCII slug, so URLs stay readable when names carry accents or "ñ".
pub fn slug_or(name: &str, fallback: &str) -> String {
    let slug = name.ascii().slug();

    if slug.is_empty() { fallback.to_string() } else { slug }
}

#[factory(Product)]
pub struct ProductFactory;

impl ProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Product> {
        create!(Product {
            tenant: Tenant::factory(),
            name: fake.words(2),
            slug: fake.unique().slug(),
            base_price: fake.decimal(5..=500, 2),
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|product, _| product.is_active(false))
    }
}

/// A sellable option of a product, such as "Talla M / Negro". Every product has at least one, and
/// stock always lives on the variant.
#[model(table = "product_variants")]
pub struct ProductVariant {
    pub id: u64,
    pub tenant_id: u64,
    pub product_id: u64,
    pub name: String,
    pub sku: Option<String>,
    /// `None` sells the variant at the product's base price.
    pub price: Option<Decimal>,
    #[default]
    pub stock_quantity: i32,
    pub attributes: Json<Vec<VariantAttribute>>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many(foreign_key = "variant_id")]
    pub movements: HasMany<InventoryMovement>,
}

impl ProductVariant {
    pub fn price_or(&self, base_price: &Decimal) -> Decimal {
        self.price.clone().unwrap_or_else(|| base_price.clone())
    }
}

/// One descriptive pair of a variant, like `talla: M`.
#[laravel::input]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct VariantAttribute {
    #[validate(required.message("Ingresa el nombre del atributo."), max_length(40))]
    pub name: String,
    #[validate(required.message("Ingresa el valor del atributo."), max_length(80))]
    pub value: String,
}

#[model(table = "product_images")]
pub struct ProductImage {
    pub id: u64,
    pub tenant_id: u64,
    pub product_id: u64,
    pub variant_id: Option<u64>,
    pub image_path: String,
    #[default]
    pub sort_order: i32,
    #[default]
    pub is_primary: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub product: BelongsTo<Product>,
}
