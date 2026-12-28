use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;
use crate::support::owner::{self, LOCAL_OWNER_EMAIL};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = shared_user(request).await?;

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": user }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }
}

async fn shared_user(request: &Request) -> laravel::Result<Option<User>> {
    let session_user: Option<User> = request.user().await?;

    if let Some(user) = session_user {
        return Ok(Some(user));
    }

    if owner::auth_required() {
        return Ok(None);
    }

    User::query().filter(User::email.eq(LOCAL_OWNER_EMAIL)).first().await
}
