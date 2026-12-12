use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde::{Deserialize, Serialize};

use crate::http::tenancy::Tenancy;
use crate::models::{Category, Permission};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum StatusFilter {
    Active,
    Inactive,
}

#[laravel::query]
pub struct CategoryFilters {
    #[default]
    search: String,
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
pub struct NewCategory {
    #[validate(required.message("Ingresa el nombre."), max_length(120))]
    name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
}

#[laravel::input(fills = Category)]
#[validate(authenticated)]
pub struct CategoryChanges {
    #[validate(required.message("Ingresa el nombre."), max_length(120))]
    name: Sometimes<String>,
    #[validate(max_length(1000))]
    description: Sometimes<Option<String>>,
    is_active: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct CategoryResource {
    id: u64,
    name: String,
    slug: String,
    description: Option<String>,
    is_active: bool,
    products_count: u64,
}

impl From<Category> for CategoryResource {
    fn from(category: Category) -> Self {
        Self {
            id: category.id,
            products_count: category.products.count(),
            name: category.name,
            slug: category.slug,
            description: category.description,
            is_active: category.is_active,
        }
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<CategoryFilters>,
) -> laravel::Result<Json<Paginator<CategoryResource>>> {
    tenancy.authorize(Permission::ViewCatalog)?;

    let mut categories = Category::query()
        .with_count(Category::products)
        .filter(Category::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Category::name);

    let search = filters.search.trim();
    if !search.is_empty() {
        categories = categories.filter(Category::name.contains(search));
    }

    if let Some(status) = filters.status {
        categories = categories.filter(Category::is_active.eq(status == StatusFilter::Active));
    }

    let page = categories
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(CategoryResource::from);

    Ok(Json(page))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewCategory>,
) -> laravel::Result<(StatusCode, Json<CategoryResource>)> {
    tenancy.authorize(Permission::ManageCatalog)?;

    let tenant_id = tenancy.tenant_id();
    let category = create!(Category {
        tenant_id,
        slug: Category::unique_slug(tenant_id, &input.name).await?,
        name: input.name.trim(),
        description: input.description.as_deref(),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(load(category.id).await?.into())))
}

pub async fn update(
    tenancy: Tenancy,
    mut category: Category,
    Valid(input): Valid<CategoryChanges>,
) -> laravel::Result<Json<CategoryResource>> {
    tenancy.ensure_owns(category.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    update!(category { ..input }).await?;

    Ok(Json(load(category.id).await?.into()))
}

async fn load(id: u64) -> laravel::Result<Category> {
    Category::query().with_count(Category::products).find_or_fail(id).await
}
