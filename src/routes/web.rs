use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Timeout};
use laravel::prelude::*;
use laravel::routing::{Action, resource};
use laravel::time::ToSpan;

use crate::http::handlers::{auth, chats, home, providers};
use crate::http::middleware::authenticate_when_required;

pub fn routes(route: &mut Router) {
    route.get("/", home::root);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::login::show);
        route.post("/login", auth::login::store);
        route.get("/register", auth::register::show);
        route.post("/register", auth::register::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout::store);
    });

    route.middleware(authenticate_when_required).group(|route| {
        resource!(chats).except([Action::Create, Action::Edit]);
        route
            .post("/chats/{chat}/messages", chats::messages::store)
            .middleware(Timeout::after(30.minutes()))
            .middleware(LimitUploads::megabytes(220));
        route.get("/chats/{chat}/attachments/{attachment}", chats::attachments::show);
        route.delete("/chats/{chat}/attachments/{attachment}", chats::attachments::destroy);

        route.prefix("/settings").group(|route| {
            route.post("/providers/discover-models", providers::discover_models);
            resource!(providers).except([Action::Show]);
        });
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
