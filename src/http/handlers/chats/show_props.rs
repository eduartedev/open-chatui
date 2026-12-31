use std::collections::HashMap;

use laravel::db;
use serde::Serialize;
use serde_json::Value;

use crate::models::{Attachment, Message, MessageRole, MessageStatus};

#[derive(Debug, Clone, Serialize)]
pub struct AttachmentSummary {
    pub id: u64,
    pub original_name: String,
    pub kind: crate::models::AttachmentKind,
    pub byte_size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageForShow {
    pub id: u64,
    pub role: MessageRole,
    pub content: String,
    pub status: MessageStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub meta: db::Json<Value>,
    pub attachments: Vec<AttachmentSummary>,
}

pub fn messages_for_show(messages: Vec<Message>, attachments: Vec<Attachment>) -> Vec<MessageForShow> {
    let mut by_message: HashMap<u64, Vec<AttachmentSummary>> = HashMap::new();

    for attachment in attachments {
        by_message
            .entry(attachment.message_id)
            .or_default()
            .push(AttachmentSummary {
                id: attachment.id,
                original_name: attachment.original_name,
                kind: attachment.kind,
                byte_size: attachment.byte_size,
            });
    }

    messages
        .into_iter()
        .map(|message| MessageForShow {
            id: message.id,
            role: message.role,
            content: message.content,
            status: message.status,
            error: message.error,
            meta: message.meta,
            attachments: by_message.remove(&message.id).unwrap_or_default(),
        })
        .collect()
}
