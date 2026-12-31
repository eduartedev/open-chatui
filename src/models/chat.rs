use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Attachment, Message, Provider, User};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
pub struct ChatSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enabled_skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enabled_mcp: Vec<String>,
}

#[model]
pub struct Chat {
    pub id: u64,
    pub user_id: u64,
    pub provider_id: u64,
    pub model: String,
    pub title: String,
    #[default]
    pub settings: ChatSettings,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub provider: BelongsTo<Provider>,
    #[has_many]
    pub messages: HasMany<Message>,
    #[has_many]
    pub attachments: HasMany<Attachment>,
}

pub struct ChatPolicy;

#[policy]
impl ChatPolicy {
    pub fn view_any(_user: &User) -> bool {
        true
    }

    pub fn view(user: &User, chat: &Chat) -> Access {
        Self::owns(user, chat)
    }

    pub fn create(_user: &User) -> bool {
        true
    }

    pub fn update(user: &User, chat: &Chat) -> Access {
        Self::owns(user, chat)
    }

    pub fn delete(user: &User, chat: &Chat) -> Access {
        Self::owns(user, chat)
    }
}

impl ChatPolicy {
    fn owns(user: &User, chat: &Chat) -> Access {
        if user.id == chat.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Chat)]
pub struct ChatFactory;

impl ChatFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Chat> {
        create!(Chat {
            user: User::factory(),
            provider: Provider::factory(),
            model: "gpt-4o-mini",
            title: fake.sentence(),
            settings: ChatSettings::default(),
        })
    }
}
