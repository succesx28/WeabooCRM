use laravel::inertia::{self, Page, props};

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, Role};

pub async fn index(tenancy: Tenancy) -> laravel::Result<Page> {
    tenancy.authorize(Permission::ViewUsers)?;

    Ok(inertia::render(
        "panel/users/Index",
        props! {
            assignable_roles => assignable_roles(&tenancy),
            can_manage => tenancy.can(Permission::ManageUsers),
        },
    ))
}

pub fn assignable_roles(tenancy: &Tenancy) -> Vec<Role> {
    [Role::SuperAdmin, Role::Admin, Role::Seller, Role::DeliveryOperator]
        .into_iter()
        .filter(|role| *role != Role::SuperAdmin || tenancy.can(Permission::AssignSuperAdmin))
        .collect()
}
