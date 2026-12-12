use app::models::{Membership, Role, Tenant, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant, role: Role) -> laravel::Result<(User, Membership)> {
    let membership = Membership::factory()
        .for_(Membership::tenant, tenant)
        .role(role)
        .create()
        .await?;
    let user = User::find_or_fail(membership.user_id).await?;

    Ok((user, membership))
}

#[laravel::test]
async fn admins_see_the_users_page(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;

    app.get("/panel/usuarios")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("panel/users/Index")
        .equals("assignable_roles", json!(["admin", "seller", "delivery_operator"]))
        .equals("can_manage", true);

    Ok(())
}

#[laravel::test]
async fn sellers_cannot_see_or_list_users(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (seller, _) = member_of(&tenant, Role::Seller).await?;

    app.get("/panel/usuarios").acting_as(&seller).await.assert_forbidden();
    app.get("/panel/api/members")
        .acting_as(&seller)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_list_only_shows_the_current_tenants_members(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;
    let (colleague, _) = member_of(&tenant, Role::Seller).await?;
    let (stranger, _) = member_of(&other, Role::Seller).await?;

    app.get("/panel/api/members")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_fragment(json!({ "email": colleague.email, "role": "seller" }))
        .assert_json_missing(json!({ "email": stranger.email }))
        .assert_json_missing_path("data.0.password");

    Ok(())
}

#[laravel::test]
async fn the_list_filters_by_search_and_role_and_paginates(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;
    let maria = create!(User::factory() { name: "María Quispe" }).await?;
    create!(Membership {
        tenant: &tenant,
        user: &maria,
        role: Role::Seller
    })
    .await?;
    Membership::factory()
        .for_(Membership::tenant, &tenant)
        .count(3)
        .create()
        .await?;

    app.get("/panel/api/members?search=quispe")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "María Quispe");

    app.get("/panel/api/members?role=admin")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.email", admin.email.as_str());

    app.get("/panel/api/members?per_page=2&page=2")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("total", 5)
        .assert_json_path("current_page", 2)
        .assert_json_count_at("data", 2);

    app.get("/panel/api/members?per_page=5000")
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_json_path("per_page", 20);

    Ok(())
}

#[laravel::test]
async fn admins_add_members_to_their_tenant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;

    app.post("/panel/api/members")
        .acting_as(&admin)
        .json(json!({
            "name": "Rosa Huamán",
            "email": "Rosa@Example.com",
            "password": "secreto123",
            "role": "seller",
        }))
        .await
        .assert_created()
        .assert_json(json!({ "name": "Rosa Huamán", "email": "rosa@example.com", "role": "seller" }));

    let rosa = User::first_where(User::email.eq("rosa@example.com"))
        .await?
        .expect("Rosa was created");
    app.assert_database_has(
        "memberships",
        json!({ "tenant_id": tenant.id, "user_id": rosa.id, "role": "seller" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn new_members_are_validated(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;

    app.post("/panel/api/members")
        .acting_as(&admin)
        .json(json!({ "name": "", "email": admin.email, "password": "corta", "role": "owner" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[
            ("name", "Ingresa el nombre."),
            ("email", "Ese correo ya está registrado."),
            ("password", "al menos 8 caracteres"),
            ("role", "Elige un rol válido."),
        ]);

    Ok(())
}

#[laravel::test]
async fn only_super_admins_grant_the_super_admin_role(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;
    let (owner, _) = member_of(&tenant, Role::SuperAdmin).await?;
    let new_member =
        |email: &str| json!({ "name": "Nuevo", "email": email, "password": "secreto123", "role": "super_admin" });

    app.post("/panel/api/members")
        .acting_as(&admin)
        .json(new_member("a@example.com"))
        .await
        .assert_forbidden();

    app.post("/panel/api/members")
        .acting_as(&owner)
        .json(new_member("b@example.com"))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn admins_change_roles_and_deactivate_members(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::Admin).await?;
    let (_, seller) = member_of(&tenant, Role::Seller).await?;

    app.patch(format!("/panel/api/members/{}", seller.id))
        .acting_as(&admin)
        .json(json!({ "role": "delivery_operator", "is_active": false }))
        .await
        .assert_ok()
        .assert_json(json!({ "role": "delivery_operator", "is_active": false }));

    Ok(())
}

#[laravel::test]
async fn members_of_another_tenant_cannot_be_changed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, _) = member_of(&tenant, Role::SuperAdmin).await?;
    let (_, stranger) = member_of(&Tenant::factory().create().await?, Role::Seller).await?;

    app.patch(format!("/panel/api/members/{}", stranger.id))
        .acting_as(&admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_not_found();

    app.assert_database_has("memberships", json!({ "id": stranger.id, "is_active": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn admins_cannot_change_super_admins_or_themselves(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let (admin, own) = member_of(&tenant, Role::Admin).await?;
    let (_, owner) = member_of(&tenant, Role::SuperAdmin).await?;

    app.patch(format!("/panel/api/members/{}", owner.id))
        .acting_as(&admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_forbidden();

    app.patch(format!("/panel/api/members/{}", own.id))
        .acting_as(&admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_invalid_messages(&[("role", "No puedes cambiar tu propio rol")]);

    Ok(())
}
