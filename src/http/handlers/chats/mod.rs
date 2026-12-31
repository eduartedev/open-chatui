pub mod attachments;
pub mod messages;
mod show_props;

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;

use crate::models::{Attachment, Chat, ChatPolicy, ChatSettings, Provider, User};

use self::show_props::messages_for_show;
use crate::support::owner::current_owner;

#[laravel::auth::page(home)]
pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let owner = current_owner(auth).await?;

    let chats = Chat::query()
        .filter(Chat::user_id.eq(owner.id))
        .order_by(Chat::updated_at.desc())
        .order_by(Chat::id.desc())
        .get()
        .await?;

    let providers = Provider::query()
        .filter(Provider::user_id.eq(owner.id) & Provider::enabled.eq(true))
        .order_by(Provider::name.asc())
        .get()
        .await?;

    Ok(inertia::render(
        "Chats/Index",
        props! {
            chats,
            providers,
            chat => Option::<Chat>::None,
            messages => Vec::<crate::models::Message>::new(),
        },
    ))
}

pub async fn show(auth: Auth<User>, chat: Chat) -> laravel::Result<Page> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::view, &chat).await?;

    let chats = Chat::query()
        .filter(Chat::user_id.eq(owner.id))
        .order_by(Chat::updated_at.desc())
        .order_by(Chat::id.desc())
        .get()
        .await?;

    let providers = Provider::query()
        .filter(Provider::user_id.eq(owner.id) & Provider::enabled.eq(true))
        .order_by(Provider::name.asc())
        .get()
        .await?;

    let messages = chat.messages().order_by(crate::models::Message::id.asc()).get().await?;
    let attachments = Attachment::query()
        .filter(Attachment::chat_id.eq(chat.id))
        .order_by(Attachment::id.asc())
        .get()
        .await?;
    let messages = messages_for_show(messages, attachments);

    Ok(inertia::render(
        "Chats/Show",
        props! {
            chats,
            providers,
            chat => &chat,
            messages,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreChat {
    #[validate(required, exists(Provider::id))]
    pub provider_id: u64,
    #[validate(required, max_length(255))]
    pub model: String,
    #[validate(max_length(255))]
    pub title: Option<String>,
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<StoreChat>) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::create, ()).await?;

    let provider = Provider::find_or_fail(form.provider_id).await?;
    if provider.user_id != owner.id {
        laravel::abort!(404);
    }

    let title = form
        .title
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "New chat".into());

    let chat = create!(Chat {
        user: &owner,
        provider_id: form.provider_id,
        model: form.model,
        title,
        settings: ChatSettings::default(),
    })
    .await?;

    Ok(redirect!(show, &chat))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateChat {
    #[validate(max_length(255))]
    pub title: Sometimes<String>,
    #[validate(max_length(255))]
    pub model: Sometimes<String>,
    #[validate(exists(Provider::id))]
    pub provider_id: Sometimes<u64>,
    #[validate(max_length(32000))]
    pub system_prompt: Sometimes<Option<String>>,
    #[validate(between(0.0, 2.0))]
    pub temperature: Sometimes<Option<f64>>,
}

pub async fn update(auth: Auth<User>, mut chat: Chat, Valid(form): Valid<UpdateChat>) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::update, &chat).await?;

    if let Sometimes::Present(provider_id) = form.provider_id {
        let provider = Provider::find_or_fail(provider_id).await?;
        if provider.user_id != owner.id {
            laravel::abort!(404);
        }
        update!(chat { provider_id }).await?;
    }
    if let Sometimes::Present(title) = form.title {
        update!(chat { title }).await?;
    }
    if let Sometimes::Present(model) = form.model {
        update!(chat { model }).await?;
    }

    let mut settings = chat.settings.clone();
    let mut settings_changed = false;

    if let Sometimes::Present(system_prompt) = form.system_prompt {
        settings.system_prompt = system_prompt.and_then(|value| {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        });
        settings_changed = true;
    }

    if let Sometimes::Present(temperature) = form.temperature {
        settings.temperature = temperature;
        settings_changed = true;
    }

    if settings_changed {
        update!(chat { settings }).await?;
    }

    Ok(redirect!(show, &chat))
}

pub async fn destroy(auth: Auth<User>, chat: Chat) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ChatPolicy::delete, &chat).await?;

    crate::actions::chat::purge_attachment_storage::delete_chat_attachment_files(&chat).await?;
    chat.delete().await?;

    Ok(redirect!(index))
}
