use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Tenant, User};

/// A user's role inside one tenant. Platform administration is `User::is_platform_admin`, not a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    SuperAdmin,
    Admin,
    Seller,
    DeliveryOperator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ViewDashboard,
    ViewUsers,
    ManageUsers,
    AssignSuperAdmin,
    ViewCatalog,
    ManageCatalog,
    ViewOrders,
    ManageOrders,
    /// Work leads, customers and opportunities. Alone, only the ones assigned to you.
    ViewCrm,
    /// See every lead, customer and opportunity of the tenant, and assign them.
    ManageCrm,
    /// Use the to-do board. Alone, only the tasks you created or were given.
    ViewTasks,
    /// See every task of the tenant, and give tasks to anyone.
    ManageTasks,
    /// Edit the store's tax identity and document series.
    ManageCompany,
    /// Read the sales, orders and customers reports.
    ViewReports,
    /// Read the audit trail of sensitive actions.
    ViewAuditLog,
    /// Work the delivery route. Alone, only the deliveries given to you; `ManageOrders` sees and assigns all.
    ViewDeliveries,
}

impl Role {
    pub fn permissions(self) -> &'static [Permission] {
        use Permission::*;

        match self {
            Role::SuperAdmin => &[
                ViewDashboard,
                ViewUsers,
                ManageUsers,
                AssignSuperAdmin,
                ViewCatalog,
                ManageCatalog,
                ViewOrders,
                ManageOrders,
                ViewCrm,
                ManageCrm,
                ViewTasks,
                ManageTasks,
                ManageCompany,
                ViewReports,
                ViewAuditLog,
                ViewDeliveries,
            ],
            Role::Admin => &[
                ViewDashboard,
                ViewUsers,
                ManageUsers,
                ViewCatalog,
                ManageCatalog,
                ViewOrders,
                ManageOrders,
                ViewCrm,
                ManageCrm,
                ViewTasks,
                ManageTasks,
                ManageCompany,
                ViewReports,
                ViewAuditLog,
                ViewDeliveries,
            ],
            Role::Seller => &[ViewDashboard, ViewCatalog, ViewOrders, ViewCrm, ViewTasks],
            Role::DeliveryOperator => &[ViewDashboard, ViewTasks, ViewDeliveries],
        }
    }

    pub fn grants(self, permission: Permission) -> bool {
        self.permissions().contains(&permission)
    }
}

#[model]
pub struct Membership {
    pub id: u64,
    pub tenant_id: u64,
    pub user_id: u64,
    pub role: Role,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(Membership)]
pub struct MembershipFactory;

impl MembershipFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Membership> {
        create!(Membership {
            tenant: Tenant::factory(),
            user: User::factory(),
            role: Role::Seller,
        })
    }

    pub fn role(self, role: Role) -> Self {
        self.state(move |membership, _| membership.role(role))
    }

    pub fn inactive(self) -> Self {
        self.state(|membership, _| membership.is_active(false))
    }
}
