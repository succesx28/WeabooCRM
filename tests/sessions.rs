use app::models::{Membership, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");
}

#[laravel::test]
async fn users_log_in_with_their_password(app: Application) -> laravel::Result<()> {
    let membership = Membership::factory().create().await?;
    let user = User::find_or_fail(membership.user_id).await?;

    let response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect_to("/panel").assert_authenticated_as(&user);

    app.get("/panel").with_cookies_from(&response).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "incorrecta")])
        .await
        .assert_invalid_messages(&[("email", "El correo o la contraseña no son correctos.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn deactivated_users_cannot_log_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().inactive().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "Esta cuenta está desactivada.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failures_lock_the_login(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "bloqueo@example.com" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", "bloqueo@example.com"), ("password", "x")])
            .await;
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "Demasiados intentos")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}
