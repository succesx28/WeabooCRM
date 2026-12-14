use laravel::db;
use laravel::hash::Password;
use laravel::model::{create, update};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;
use serde_json::json;

use crate::http::tenancy::Tenancy;
use crate::models::{AuditAction, AuditEntity, Membership, Permission, Role, User};

#[laravel::query]
pub struct MemberFilters {
    #[default]
    search: String,
    role: Option<Role>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewMember {
    #[validate(required.message("Ingresa el nombre."), max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Ingresa el correo."),
        email.message("Ingresa un correo válido."),
        max_length(255),
        unique(User::email).message("Ese correo ya está registrado."),
    )]
    email: String,
    #[validate(max_length(30))]
    phone: Option<String>,
    #[validate(
        required.message("Ingresa una contraseña."),
        password.message("La contraseña debe tener al menos 8 caracteres."),
    )]
    password: Password,
    #[validate(invalid = "Elige un rol válido.")]
    role: Role,
}

#[laravel::input]
#[validate(authenticated)]
pub struct MemberChanges {
    #[validate(invalid = "Elige un rol válido.")]
    role: Sometimes<Role>,
    is_active: Sometimes<bool>,
}

#[derive(Serialize)]
pub struct MemberResource {
    id: u64,
    user_id: u64,
    name: String,
    email: String,
    phone: Option<String>,
    role: Role,
    is_active: bool,
    created_at: Timestamp,
}

impl From<Membership> for MemberResource {
    fn from(membership: Membership) -> Self {
        let user = &*membership.user;

        Self {
            id: membership.id,
            user_id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            phone: user.phone.clone(),
            role: membership.role,
            is_active: membership.is_active,
            created_at: membership.created_at,
        }
    }
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<MemberFilters>,
) -> laravel::Result<Json<Paginator<MemberResource>>> {
    tenancy.authorize(Permission::ViewUsers)?;

    let mut members = Membership::query()
        .with(Membership::user)
        .filter(Membership::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Membership::id.desc());

    let search = filters.search.trim();
    if !search.is_empty() {
        members = members.has_where(
            Membership::user,
            User::name.contains(search) | User::email.contains(search),
        );
    }

    if let Some(role) = filters.role {
        members = members.filter(Membership::role.eq(role));
    }

    let page = members
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(MemberResource::from);

    Ok(Json(page))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewMember>,
) -> laravel::Result<(StatusCode, Json<MemberResource>)> {
    tenancy.authorize(Permission::ManageUsers)?;
    authorize_role(&tenancy, input.role)?;

    let tenant_id = tenancy.tenant_id();

    let membership = db::transaction(async |_| {
        let user = create!(User {
            name: &input.name,
            email: &input.email,
            phone: input.phone.as_deref(),
            password: &input.password,
        })
        .await?;

        let membership = create!(Membership {
            tenant_id,
            user_id: user.id,
            role: input.role,
        })
        .await?;

        Ok(membership)
    })
    .await?;
    tenancy
        .audit(
            AuditAction::MemberCreated,
            (AuditEntity::Membership, membership.id),
            json!({ "email": input.email, "role": input.role }),
        )
        .await?;

    Ok((StatusCode::CREATED, Json(load(membership.id).await?.into())))
}

pub async fn update(
    tenancy: Tenancy,
    mut membership: Membership,
    Valid(input): Valid<MemberChanges>,
) -> laravel::Result<Json<MemberResource>> {
    tenancy.ensure_owns(membership.tenant_id)?;

    tenancy.authorize(Permission::ManageUsers)?;
    authorize_role(&tenancy, membership.role)?;

    if let Some(role) = input.role.present() {
        authorize_role(&tenancy, *role)?;
    }

    if membership.id == tenancy.membership.id {
        invalid!(role => "No puedes cambiar tu propio rol ni desactivarte.");
    }

    let entity = (AuditEntity::Membership, membership.id);

    if let Some(&role) = input.role.present()
        && role != membership.role
    {
        let from = membership.role;
        update!(membership { role }).await?;
        tenancy
            .audit(
                AuditAction::MemberRoleChanged,
                entity,
                json!({ "from": from, "to": role }),
            )
            .await?;
    }

    if let Some(&is_active) = input.is_active.present()
        && is_active != membership.is_active
    {
        update!(membership { is_active }).await?;
        tenancy
            .audit(
                AuditAction::MemberActivationChanged,
                entity,
                json!({ "is_active": is_active }),
            )
            .await?;
    }

    Ok(Json(load(membership.id).await?.into()))
}

/// Only a tenant's super admins may grant the super admin role or change another super admin.
fn authorize_role(tenancy: &Tenancy, role: Role) -> laravel::Result<()> {
    if role == Role::SuperAdmin {
        tenancy.authorize(Permission::AssignSuperAdmin)?;
    }

    Ok(())
}

async fn load(id: u64) -> laravel::Result<Membership> {
    Membership::query().with(Membership::user).find_or_fail(id).await
}
