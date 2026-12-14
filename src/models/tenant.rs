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

/// How visitors of the online store reach the business, and the policies they accept.
#[model]
pub struct StoreProfile {
    pub id: u64,
    pub tenant_id: u64,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub whatsapp_phone: Option<String>,
    pub address: Option<String>,
    pub opening_hours: Option<String>,
    pub privacy_policy: Option<String>,
    pub terms: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl StoreProfile {
    pub async fn of(tenant_id: u64) -> laravel::Result<Option<StoreProfile>> {
        StoreProfile::query()
            .filter(StoreProfile::tenant_id.eq(tenant_id))
            .first()
            .await
    }
}
