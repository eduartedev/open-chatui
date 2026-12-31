use laravel::auth::Auth;
use laravel::http::UploadedFile;
use laravel::http::sse::EventStream;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::Valid;

use crate::actions::chat::{IncomingAttachment, MAX_ATTACHMENTS_PER_MESSAGE, SendMessageInput, send_message};
use crate::models::{Chat, ChatPolicy, MessagePolicy, User};
use crate::support::owner::current_owner;

#[laravel::input]
#[validate(anyone)]
pub struct StoreMessage {
    #[validate(max_length(32000))]
    pub content: Option<String>,
    #[serde(default)]
    pub attachments: Vec<UploadedFile>,
}

pub async fn store(auth: Auth<User>, chat: Chat, Valid(form): Valid<StoreMessage>) -> laravel::Result<EventStream> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::view, &chat).await?;
    owner.authorize(MessagePolicy::create, &chat).await?;

    let key = format!("chat-messages:{}", owner.id);
    rate_limit::check(&key, Limit::per_minute(30)).await??;
    rate_limit::hit(&key, Limit::per_minute(30)).await?;

    let content = form.content.unwrap_or_default().trim().to_string();

    let mut incoming = Vec::new();
    for file in form.attachments {
        incoming.push(IncomingAttachment {
            original_name: file.client_name().to_string(),
            bytes: file.bytes().await?,
        });
    }

    let file_limit_exceeded = incoming.len() > MAX_ATTACHMENTS_PER_MESSAGE;
    if file_limit_exceeded {
        incoming.truncate(MAX_ATTACHMENTS_PER_MESSAGE);
    }

    if content.is_empty() && incoming.is_empty() {
        laravel::abort!(422, "Message content is required.");
    }

    send_message(
        chat,
        SendMessageInput {
            content,
            files: incoming,
            file_limit_exceeded,
        },
    )
    .await
}
