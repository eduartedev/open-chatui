use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Attachment, Chat, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    Pending,
    Streaming,
    Complete,
    Error,
    Cancelled,
}

#[model]
pub struct Message {
    pub id: u64,
    pub chat_id: u64,
    pub role: MessageRole,
    pub content: String,
    #[default]
    pub status: MessageStatus,
    pub error: Option<String>,
    #[default]
    pub meta: db::Json<serde_json::Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub chat: BelongsTo<Chat>,
    #[has_many]
    pub attachments: HasMany<Attachment>,
}

pub struct MessagePolicy;

#[policy]
impl MessagePolicy {
    pub async fn view(user: &User, message: &Message) -> laravel::Result<Access> {
        Self::owns_chat(user, message).await
    }

    pub fn create(user: &User, chat: &Chat) -> Access {
        if user.id == chat.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }

    pub async fn update(user: &User, message: &Message) -> laravel::Result<Access> {
        Self::owns_chat(user, message).await
    }

    pub async fn delete(user: &User, message: &Message) -> laravel::Result<Access> {
        Self::owns_chat(user, message).await
    }
}

impl MessagePolicy {
    async fn owns_chat(user: &User, message: &Message) -> laravel::Result<Access> {
        let Some(chat) = Chat::find(message.chat_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if user.id == chat.user_id {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }
}

#[factory(Message)]
pub struct MessageFactory;

impl MessageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Message> {
        create!(Message {
            chat: Chat::factory(),
            role: MessageRole::User,
            content: fake.paragraph(),
            status: MessageStatus::Complete,
            meta: db::Json(serde_json::json!({})),
        })
    }

    pub fn system(self) -> Self {
        self.state(|message, _| message.role(MessageRole::System))
    }

    pub fn assistant(self) -> Self {
        self.state(|message, _| message.role(MessageRole::Assistant))
    }

    pub fn tool(self) -> Self {
        self.state(|message, _| message.role(MessageRole::Tool))
    }

    pub fn streaming(self) -> Self {
        self.state(|message, _| message.status(MessageStatus::Streaming))
    }

    pub fn errored(self) -> Self {
        self.state(|message, _| {
            message
                .status(MessageStatus::Error)
                .error(Some("generation failed".to_string()))
        })
    }
}
