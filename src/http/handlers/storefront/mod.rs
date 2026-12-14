//! The public store of each tenant, at `/tienda/{slug}`. Shows only active records.

pub mod cart_items;
pub mod cart_pages;
pub mod carts;
pub mod checkout_pages;
pub mod contact_requests;
pub mod delivery_slots;
pub mod home;
pub mod legal_pages;
pub mod order_payments;
pub mod orders;
pub mod product_pages;
pub mod products;

use serde::Serialize;

use crate::models::{Category, CompanySettings, Product, StoreProfile, Tenant};

/// What every store page shows about the business: its name and, once filled in, how to reach it.
#[derive(Serialize)]
pub struct StoreSummary {
    name: String,
    slug: String,
    legal_name: Option<String>,
    ruc: Option<String>,
    contact_phone: Option<String>,
    contact_email: Option<String>,
    whatsapp_url: Option<String>,
    address: Option<String>,
    opening_hours: Option<String>,
    has_privacy_policy: bool,
    has_terms: bool,
}

pub async fn store_summary(tenant: &Tenant) -> laravel::Result<StoreSummary> {
    let profile = StoreProfile::of(tenant.id).await?;
    let company = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenant.id))
        .first()
        .await?;
    let profile = profile.as_ref();
    let filled = |text: Option<&String>| text.is_some_and(|text| !text.trim().is_empty());

    Ok(StoreSummary {
        name: tenant.name.clone(),
        slug: tenant.slug.clone(),
        legal_name: company.as_ref().map(|company| company.legal_name.clone()),
        ruc: company.as_ref().map(|company| company.ruc.clone()),
        contact_phone: profile.and_then(|profile| profile.contact_phone.clone()),
        contact_email: profile.and_then(|profile| profile.contact_email.clone()),
        whatsapp_url: profile
            .and_then(|profile| profile.whatsapp_phone.as_deref())
            .map(|phone| {
                format!(
                    "https://wa.me/{}",
                    phone.chars().filter(char::is_ascii_digit).collect::<String>()
                )
            }),
        address: profile.and_then(|profile| profile.address.clone()),
        opening_hours: profile.and_then(|profile| profile.opening_hours.clone()),
        has_privacy_policy: filled(profile.and_then(|profile| profile.privacy_policy.as_ref())),
        has_terms: filled(profile.and_then(|profile| profile.terms.as_ref())),
    })
}

fn ensure_open(tenant: &Tenant) -> laravel::Result<()> {
    if tenant.is_active {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

/// Categories a customer may browse: active ones of this store.
async fn visible_categories(tenant: &Tenant) -> laravel::Result<Vec<Category>> {
    Category::query()
        .filter(Category::tenant_id.eq(tenant.id) & Category::is_active.eq(true))
        .order_by(Category::name)
        .get()
        .await
}

/// Products a customer may see: active, and outside any deactivated category.
async fn visible_products(tenant: &Tenant) -> laravel::Result<laravel::db::Builder<Product>> {
    let hidden_categories: Vec<u64> = Category::query()
        .filter(Category::tenant_id.eq(tenant.id) & Category::is_active.eq(false))
        .get()
        .await?
        .into_iter()
        .map(|category| category.id)
        .collect();

    let mut products = Product::query().filter(Product::tenant_id.eq(tenant.id) & Product::is_active.eq(true));

    if !hidden_categories.is_empty() {
        products = products.filter(Product::category_id.is_null() | Product::category_id.is_not_in(hidden_categories));
    }

    Ok(products)
}
