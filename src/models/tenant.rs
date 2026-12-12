use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Membership;

#[model]
pub struct Tenant {
    pub id: u64,
    pub name: String,
    pub slug: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<Membership>,
}

#[factory(Tenant)]
pub struct TenantFactory;

impl TenantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tenant> {
        create!(Tenant {
            name: fake.company(),
            slug: fake.unique().slug(),
        })
    }

    pub fn inactive(self) -> Self {
        self.state(|tenant, _| tenant.is_active(false))
    }
}
