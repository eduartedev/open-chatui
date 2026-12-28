use laravel::auth::Auth;
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::actions::chat::send_message;
use crate::models::{Chat, ChatPolicy, MessagePolicy, User};
use crate::support::owner::current_owner;

#[laravel::input]
#[validate(anyone)]
pub struct StoreMessage {
    #[validate(required, max_length(32000))]
    pub content: String,
}

pub async fn store(auth: Auth<User>, chat: Chat, form: ValidRequest<StoreMessage>) -> laravel::Result<EventStream> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::view, &chat).await?;
    owner.authorize(MessagePolicy::create, &chat).await?;

    let key = format!("chat-messages:{}", owner.id);
    rate_limit::check(&key, Limit::per_minute(30)).await??;
    rate_limit::hit(&key, Limit::per_minute(30)).await?;

    let content = form.content.trim().to_string();
    if content.is_empty() {
        laravel::abort!(422, "Message content is required.");
    }

    send_message(chat, content).await
}
