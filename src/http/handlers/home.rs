use laravel::prelude::*;

use crate::http::handlers::chats;

pub async fn root() -> Redirect {
    redirect!(chats::index)
}
