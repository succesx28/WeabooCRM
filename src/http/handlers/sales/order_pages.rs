use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::{Order, Permission};

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewOrders)?;

    Ok(inertia::render("panel/orders/Index", props! {}))
}

pub async fn show(tenancy: Tenancy, order: Order) -> laravel::Result<Page> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ViewOrders)?;

    Ok(inertia::render(
        "panel/orders/Show",
        props! {
            order_id => order.id,
            order_number => order.order_number,
            can_manage => tenancy.can(Permission::ManageOrders),
        },
    ))
}
