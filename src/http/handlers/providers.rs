use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::models::{
    Chat, Provider, ProviderCapabilities, ProviderDriver, ProviderModel, ProviderModels, ProviderPolicy, User,
};
use crate::services::llm::{list_openai_compatible_models, normalize_openai_compatible_base_url};
use crate::support::local_llm_url::ensure_local_llm_base_url;
use crate::support::owner::current_owner;

async fn sidebar_lists(owner: &User) -> laravel::Result<(Vec<Chat>, Vec<Provider>)> {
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

    Ok((chats, providers))
}

pub async fn index(auth: Auth<User>) -> laravel::Result<Page> {
    let owner = current_owner(auth).await?;

    let providers = Provider::query()
        .filter(Provider::user_id.eq(owner.id))
        .order_by(Provider::name.asc())
        .get()
        .await?;

    let (chats, sidebar_providers) = sidebar_lists(&owner).await?;

    Ok(inertia::render(
        "Settings/Providers/Index",
        props! {
            providers,
            chats,
            sidebar_providers,
        },
    ))
}

pub async fn create(auth: Auth<User>) -> laravel::Result<Page> {
    let owner = current_owner(auth).await?;
    owner.authorize(ProviderPolicy::create, ()).await?;

    let (chats, sidebar_providers) = sidebar_lists(&owner).await?;

    Ok(inertia::render(
        "Settings/Providers/Create",
        props! {
            chats,
            sidebar_providers,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreProvider {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_length(2048))]
    pub base_url: String,
    #[validate(max_length(2048))]
    pub api_key: Option<String>,
    pub models: Option<String>,
    pub enabled: Option<bool>,
}

fn parse_models(raw: Option<String>) -> Vec<ProviderModel> {
    raw.unwrap_or_default()
        .split(|c| c == ',' || c == '\n')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|name| ProviderModel {
            name: name.to_string(),
            vision: None,
        })
        .collect()
}

pub async fn store(auth: Auth<User>, Valid(form): Valid<StoreProvider>) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ProviderPolicy::create, ()).await?;

    let models = parse_models(form.models);
    if models.is_empty() {
        laravel::abort!(422, "Select at least one model.");
    }

    create!(Provider {
        user: &owner,
        name: form.name,
        driver: ProviderDriver::OpenaiCompatible,
        base_url: normalize_openai_compatible_base_url(form.base_url),
        api_key: form.api_key.unwrap_or_default(),
        models: ProviderModels::new(models),
        capabilities: ProviderCapabilities::default(),
        enabled: form.enabled.unwrap_or(true),
    })
    .await?;

    Ok(redirect!(index))
}

pub async fn edit(auth: Auth<User>, provider: Provider) -> laravel::Result<Page> {
    let owner = current_owner(auth).await?;
    owner.authorize(ProviderPolicy::update, &provider).await?;

    let (chats, sidebar_providers) = sidebar_lists(&owner).await?;

    Ok(inertia::render(
        "Settings/Providers/Edit",
        props! {
            provider => &provider,
            chats,
            sidebar_providers,
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateProvider {
    #[validate(max_length(255))]
    pub name: Sometimes<String>,
    #[validate(max_length(2048))]
    pub base_url: Sometimes<String>,
    #[validate(max_length(2048))]
    pub api_key: Sometimes<Option<String>>,
    pub models: Sometimes<String>,
    pub enabled: Sometimes<bool>,
}

pub async fn update(
    auth: Auth<User>,
    mut provider: Provider,
    Valid(form): Valid<UpdateProvider>,
) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ProviderPolicy::update, &provider).await?;

    if let Sometimes::Present(name) = form.name {
        update!(provider { name }).await?;
    }
    if let Sometimes::Present(base_url) = form.base_url {
        update!(provider {
            base_url: normalize_openai_compatible_base_url(base_url)
        })
        .await?;
    }
    if let Sometimes::Present(Some(api_key)) = form.api_key {
        if !api_key.is_empty() {
            update!(provider { api_key }).await?;
        }
    }
    if let Sometimes::Present(models) = form.models {
        let parsed = parse_models(Some(models));
        update!(provider {
            models: ProviderModels::new(parsed)
        })
        .await?;
    }
    if let Sometimes::Present(enabled) = form.enabled {
        update!(provider { enabled }).await?;
    }

    Ok(redirect!(index))
}

#[laravel::input]
#[validate(anyone)]
pub struct DiscoverModels {
    #[validate(required, max_length(2048))]
    pub base_url: String,
    #[validate(max_length(2048))]
    pub api_key: Option<String>,
    pub provider_id: Option<u64>,
}

pub async fn discover_models(
    auth: Auth<User>,
    Valid(form): Valid<DiscoverModels>,
) -> laravel::Result<laravel::http::Response> {
    let owner = current_owner(auth).await?;

    let api_key = match form.provider_id {
        Some(id) => {
            let provider = Provider::find_or_fail(id).await?;
            owner.authorize(ProviderPolicy::update, &provider).await?;
            if let Some(key) = form.api_key.filter(|value| !value.is_empty()) {
                key
            } else {
                provider.api_key.to_string()
            }
        }
        None => {
            owner.authorize(ProviderPolicy::create, ()).await?;
            form.api_key.unwrap_or_default()
        }
    };

    if let Err(message) = ensure_local_llm_base_url(&form.base_url) {
        laravel::abort!(422, message);
    }

    let models = match list_openai_compatible_models(form.base_url, api_key).await {
        Ok(models) => models,
        Err(error) => {
            let message = error.to_string();
            return Ok(Json(json!({
                "message": message,
                "errors": { "base_url": [message] },
            }))
            .with_status(StatusCode::UNPROCESSABLE_ENTITY));
        }
    };

    Ok(Json(json!({ "models": models })).into_response())
}

pub async fn destroy(auth: Auth<User>, provider: Provider) -> laravel::Result<Redirect> {
    let owner = current_owner(auth).await?;
    owner.authorize(ProviderPolicy::delete, &provider).await?;

    provider.delete().await?;

    Ok(redirect!(index))
}
