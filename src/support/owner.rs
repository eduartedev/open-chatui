use laravel::auth::Auth;

use crate::config::auth::AuthConfig;
use crate::models::User;

pub const LOCAL_OWNER_EMAIL: &str = "local@open-chatui.local";
pub const LOCAL_OWNER_NAME: &str = "Local Owner";

pub fn auth_required() -> bool {
    laravel::config().section::<AuthConfig>().required
}

pub async fn local_owner() -> laravel::Result<User> {
    User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await
}

/// Ownership principal for the request: session user when `AUTH_REQUIRED=true`,
/// otherwise the seeded Local Owner (login is not forced).
pub async fn resolve_owner(session_user: Option<User>) -> laravel::Result<User> {
    if auth_required() {
        let Some(user) = session_user else {
            laravel::abort!(401);
        };

        return Ok(user);
    }

    local_owner().await
}

pub async fn current_owner(auth: Auth<User>) -> laravel::Result<User> {
    resolve_owner(auth.user().await?).await
}
