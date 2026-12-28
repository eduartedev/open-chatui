use laravel::auth::Authenticate;
use laravel::http::{Middleware, Next, middleware};
use laravel::prelude::*;

use crate::support::owner;

/// Runs [`Authenticate`] only when `AUTH_REQUIRED=true`.
#[middleware]
pub async fn authenticate_when_required(request: Request, next: Next) -> laravel::Result<Response> {
    if owner::auth_required() {
        return Middleware::handle(&Authenticate, request, next).await;
    }

    Ok(next.run(request).await)
}
