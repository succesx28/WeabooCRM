use laravel::inertia::{self, Page, props};

use crate::http::handlers::crm::leads::today;
use crate::http::handlers::storefront::checkout_pages::slot_options;
use crate::http::tenancy::Tenancy;
use crate::models::Permission;

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewDeliveries)?;

    Ok(inertia::render(
        "panel/deliveries/Index",
        props! {
            today => today()?,
            delivery_slots => slot_options(),
            can_manage => tenancy.can(Permission::ManageOrders),
            can_configure => tenancy.can(Permission::ManageCompany),
        },
    ))
}
