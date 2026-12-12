//! The public store of each tenant, at `/tienda/{slug}`. Shows only active records.

pub mod cart_items;
pub mod cart_pages;
pub mod carts;
pub mod checkout_pages;
pub mod home;
pub mod order_payments;
pub mod orders;
pub mod product_pages;
pub mod products;

use crate::models::{Category, Product, Tenant};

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
