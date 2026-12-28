use laravel::auth::{Access, policy};
use laravel::crypt::Encrypted;
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Chat, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProviderDriver {
    OpenaiCompatible,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub tools: bool,
    pub vision: bool,
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        Self {
            streaming: true,
            tools: false,
            vision: false,
        }
    }
}

#[model]
pub struct Provider {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub driver: ProviderDriver,
    pub base_url: String,
    #[serde(skip)]
    pub api_key: Encrypted<String>,
    #[default]
    pub models: db::Json<Vec<String>>,
    #[default]
    pub capabilities: ProviderCapabilities,
    #[default]
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub chats: HasMany<Chat>,
}

pub struct ProviderPolicy;

#[policy]
impl ProviderPolicy {
    pub fn view_any(_user: &User) -> bool {
        true
    }

    pub fn view(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }

    pub fn create(_user: &User) -> bool {
        true
    }

    pub fn update(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }

    pub fn delete(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }
}

impl ProviderPolicy {
    fn owns(user: &User, provider: &Provider) -> Access {
        if user.id == provider.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Provider)]
pub struct ProviderFactory;

impl ProviderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Provider> {
        create!(Provider {
            user: User::factory(),
            name: fake.company(),
            driver: ProviderDriver::OpenaiCompatible,
            base_url: "https://api.openai.com/v1",
            api_key: "sk-test-key",
            models: db::Json(vec!["gpt-4o-mini".into()]),
            capabilities: ProviderCapabilities::default(),
        })
    }

    pub fn disabled(self) -> Self {
        self.state(|provider, _| provider.enabled(false))
    }
}
