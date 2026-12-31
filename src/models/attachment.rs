use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Chat, Message, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AttachmentKind {
    Image,
    Text,
    Pdf,
}

#[model]
pub struct Attachment {
    pub id: u64,
    pub message_id: u64,
    pub chat_id: u64,
    pub original_name: String,
    pub storage_path: String,
    pub kind: AttachmentKind,
    pub mime: String,
    pub byte_size: u64,
    pub extracted_text: Option<String>,
    #[default]
    pub sent_to_model: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub message: BelongsTo<Message>,
    #[belongs_to]
    pub chat: BelongsTo<Chat>,
}

pub struct AttachmentPolicy;

#[policy]
impl AttachmentPolicy {
    pub async fn view(user: &User, attachment: &Attachment) -> laravel::Result<Access> {
        Self::owns_chat(user, attachment).await
    }

    pub fn create(user: &User, chat: &Chat) -> Access {
        if user.id == chat.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }

    pub async fn delete(user: &User, attachment: &Attachment) -> laravel::Result<Access> {
        Self::owns_chat(user, attachment).await
    }
}

impl AttachmentPolicy {
    async fn owns_chat(user: &User, attachment: &Attachment) -> laravel::Result<Access> {
        let Some(chat) = Chat::find(attachment.chat_id).await? else {
            return Ok(Access::deny_as_not_found());
        };

        if user.id == chat.user_id {
            Ok(Access::allow())
        } else {
            Ok(Access::deny_as_not_found())
        }
    }
}

#[factory(Attachment)]
pub struct AttachmentFactory;

impl AttachmentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Attachment> {
        create!(Attachment {
            message: Message::factory(),
            chat: Chat::factory(),
            original_name: "note.txt",
            storage_path: format!("attachments/{}", fake.uuid()),
            kind: AttachmentKind::Text,
            mime: "text/plain",
            byte_size: 4,
            extracted_text: Some("test"),
            sent_to_model: true,
        })
    }

    pub fn image(self) -> Self {
        self.state(|attachment, fake| {
            attachment
                .kind(AttachmentKind::Image)
                .original_name("photo.png")
                .storage_path(format!("attachments/{}.png", fake.uuid()))
                .mime("image/png")
                .byte_size(1024)
                .extracted_text(None::<String>)
        })
    }

    pub fn pdf(self) -> Self {
        self.state(|attachment, fake| {
            attachment
                .kind(AttachmentKind::Pdf)
                .original_name("doc.pdf")
                .storage_path(format!("attachments/{}.pdf", fake.uuid()))
                .mime("application/pdf")
                .byte_size(2048)
                .extracted_text(Some("pdf text"))
        })
    }
}
