use app::models::User;
use app::testing;
use laravel::Application;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_with_auth() -> Application {
    testing::configure().with_env("AUTH_REQUIRED", "true").create()
}

#[laravel::test(app = app_with_auth)]
async fn guests_are_redirected_to_login(app: Application) {
    app.get("/chats").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn guests_can_view_the_login_page(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Login");
}

#[laravel::test]
async fn guests_can_view_the_register_page(app: Application) {
    app.get("/register")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Auth/Register");
}

#[laravel::test]
async fn users_can_register(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Taylor Otwell"),
            ("email", "taylor@example.com"),
            ("password", "password"),
            ("password_confirmation", "password"),
        ])
        .await;

    response.assert_redirect_to("/chats").assert_authenticated();

    app.assert_database_has(
        "users",
        json!({
            "email": "taylor@example.com",
            "name": "Taylor Otwell",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn users_can_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    let response = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect_to("/chats").assert_authenticated_as(&user);

    app.get("/chats")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Chats/Index")
        .has("auth.user");

    Ok(())
}

#[laravel::test]
async fn users_cannot_log_in_with_invalid_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn authenticated_users_are_redirected_from_guest_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login").acting_as(&user).await.assert_redirect_to("/chats");

    app.get("/register").acting_as(&user).await.assert_redirect_to("/chats");

    Ok(())
}

#[laravel::test]
async fn users_can_log_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app.post("/logout").acting_as(&user).await;

    response.assert_redirect_to("/login").assert_guest();

    Ok(())
}
