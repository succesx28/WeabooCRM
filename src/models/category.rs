use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::product::slug_or;
use crate::models::{Product, Tenant};

#[model]
pub struct Category {
    pub id: u64,
    pub tenant_id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[has_many]
    pub products: HasMany<Product>,
}

impl Category {
    /// A URL slug from the name, numbered when the tenant already uses it.
    pub async fn unique_slug(tenant_id: u64, name: &str) -> laravel::Result<String> {
        let base = slug_or(name, "categoria");
        let mut candidate = base.clone();

        for number in 2.. {
            let taken = Category::query()
                .filter(Category::tenant_id.eq(tenant_id) & Category::slug.eq(&candidate))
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

#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Category> {
        create!(Category {
            tenant: Tenant::factory(),
            name: fake.word(),
            slug: fake.unique().slug(),
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|category, _| category.is_active(false))
    }
}
