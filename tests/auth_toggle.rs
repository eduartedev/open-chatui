use app::models::User;
use app::support::owner::{self, LOCAL_OWNER_EMAIL, LOCAL_OWNER_NAME};
use app::testing;
use laravel::Application;
use laravel::testing::prelude::*;

fn app_with_auth() -> Application {
    testing::configure().with_env("AUTH_REQUIRED", "true").create()
}

#[laravel::test]
async fn guests_can_open_chats_when_auth_is_optional(app: Application) {
    app.get("/chats")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Chats/Index")
        .equals("auth.user.email", LOCAL_OWNER_EMAIL)
        .equals("auth.user.name", LOCAL_OWNER_NAME);
}

#[laravel::test]
async fn resolve_owner_uses_local_owner_when_auth_is_optional(_app: Application) -> laravel::Result<()> {
    let owner = owner::resolve_owner(None).await?;
    assert_eq!(owner.email, LOCAL_OWNER_EMAIL);
    assert_eq!(owner.name, LOCAL_OWNER_NAME);

    let other = User::factory().create().await?;
    let owner = owner::resolve_owner(Some(other)).await?;
    assert_eq!(owner.email, LOCAL_OWNER_EMAIL);

    Ok(())
}

#[laravel::test(app = app_with_auth)]
async fn resolve_owner_uses_session_user_when_auth_is_required(_app: Application) -> laravel::Result<()> {
    assert!(owner::resolve_owner(None).await.is_err());

    let user = User::factory().create().await?;
    let owner = owner::resolve_owner(Some(user.clone())).await?;
    assert_eq!(owner.id, user.id);
    assert_eq!(owner.email, user.email);

    Ok(())
}

#[laravel::test(app = app_with_auth)]
async fn guests_are_blocked_from_chats_when_auth_is_required(app: Application) {
    app.get("/chats").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn local_owner_seeder_is_idempotent(_app: Application) -> laravel::Result<()> {
    app::seeders::local_owner().await?;
    app::seeders::local_owner().await?;

    let count = User::query().filter(User::email.eq(LOCAL_OWNER_EMAIL)).count().await?;

    assert_eq!(count, 1);

    Ok(())
}
