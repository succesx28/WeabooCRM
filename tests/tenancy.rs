use app::models::{Membership, Role, Tenant, User};
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant, role: Role) -> laravel::Result<User> {
    let membership = Membership::factory()
        .for_(Membership::tenant, tenant)
        .role(role)
        .create()
        .await?;

    User::find_or_fail(membership.user_id).await
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/panel").await.assert_redirect_to("/login");
    app.get("/panel/api/members")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn users_without_a_tenant_are_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/panel").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn inactive_memberships_and_tenants_do_not_grant_access(app: Application) -> laravel::Result<()> {
    let inactive_membership = Membership::factory().inactive().create().await?;
    let inactive_tenant = Membership::factory()
        .for_(Membership::tenant, Tenant::factory().inactive())
        .create()
        .await?;

    for membership in [inactive_membership, inactive_tenant] {
        let user = User::find_or_fail(membership.user_id).await?;

        app.get("/panel").acting_as(&user).await.assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn deactivated_users_lose_access_to_the_panel(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let membership = Membership::factory()
        .for_(Membership::tenant, &tenant)
        .for_(Membership::user, User::factory().inactive())
        .create()
        .await?;
    let user = User::find_or_fail(membership.user_id).await?;

    app.get("/panel").acting_as(&user).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_panel_shares_the_current_tenant_and_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    app.get("/panel")
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_inertia()
        .component("panel/Dashboard")
        .equals("auth.tenant.id", tenant.id)
        .equals("auth.tenant.slug", tenant.slug.clone())
        .equals("auth.role", "seller")
        .equals(
            "auth.permissions",
            json!([
                "view_dashboard",
                "view_catalog",
                "view_orders",
                "view_crm",
                "view_tasks"
            ]),
        );

    Ok(())
}

#[laravel::test]
async fn users_switch_between_their_own_tenants(app: Application) -> laravel::Result<()> {
    let first = Tenant::factory().create().await?;
    let second = Tenant::factory().create().await?;
    let user = member_of(&first, Role::Admin).await?;
    Membership::factory()
        .for_(Membership::tenant, &second)
        .for_(Membership::user, &user)
        .create()
        .await?;

    app.put("/panel/empresa-actual")
        .acting_as(&user)
        .form([("tenant_id", second.id.to_string())])
        .await
        .assert_redirect_to("/panel")
        .assert_session_has("tenant_id", second.id);

    app.get("/panel")
        .acting_as(&user)
        .with_session(json!({ "tenant_id": second.id }))
        .await
        .assert_inertia()
        .equals("auth.tenant.id", second.id)
        .has_count("auth.tenants", 2);

    Ok(())
}

#[laravel::test]
async fn users_cannot_switch_into_a_tenant_they_do_not_belong_to(app: Application) -> laravel::Result<()> {
    let own = Tenant::factory().create().await?;
    let foreign = Tenant::factory().create().await?;
    let user = member_of(&own, Role::SuperAdmin).await?;

    app.put("/panel/empresa-actual")
        .acting_as(&user)
        .form([("tenant_id", foreign.id.to_string())])
        .await
        .assert_not_found();

    app.get("/panel")
        .acting_as(&user)
        .with_session(json!({ "tenant_id": foreign.id }))
        .await
        .assert_inertia()
        .equals("auth.tenant.id", own.id);

    Ok(())
}
