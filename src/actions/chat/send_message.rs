use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::db;
use laravel::http::Json;
use laravel::http::sse::{Event, EventStream};
use laravel::model::{create, update};
use serde_json::{Value, json};

use crate::actions::chat::build_user_content::build_user_content;
use crate::actions::chat::purge_attachment_storage::delete_attachment_file;
use crate::actions::chat::{
    AcceptAttachmentsResult, IncomingAttachment, OmitReason, OmittedAttachment, accept_attachments,
};
use crate::models::{Attachment, AttachmentKind, Chat, Message, MessageRole, MessageStatus, Provider, ProviderDriver};
use crate::services::llm::{
    ChatCompletionMessage, ChatCompletionRequest, Delta, LlmProvider, OpenaiCompatibleProvider, VisionKnowledge,
    resolve_model_vision,
};

pub const MAX_ATTACHMENTS_PER_MESSAGE: usize = 10;

#[derive(Debug, Clone)]
pub struct SendMessageInput {
    pub content: String,
    pub files: Vec<IncomingAttachment>,
    pub file_limit_exceeded: bool,
}

fn message_meta(reasoning: &str) -> db::Json<Value> {
    if reasoning.is_empty() {
        db::Json(json!({}))
    } else {
        db::Json(json!({ "reasoning": reasoning }))
    }
}

fn omit_reason_code(reason: OmitReason) -> &'static str {
    match reason {
        OmitReason::Size => "size",
        OmitReason::Type => "type",
        OmitReason::PdfNoText => "pdf_no_text",
        OmitReason::NoVision => "no_vision",
    }
}

struct StreamAccumulators {
    content: Mutex<String>,
    reasoning: Mutex<String>,
    disconnected: AtomicBool,
}

impl StreamAccumulators {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            content: Mutex::new(String::new()),
            reasoning: Mutex::new(String::new()),
            disconnected: AtomicBool::new(false),
        })
    }

    fn push_reasoning(self: &Arc<Self>, text: &str) {
        if let Ok(mut reasoning) = self.reasoning.lock() {
            reasoning.push_str(text);
        }
    }

    fn push_content(self: &Arc<Self>, text: &str) {
        if let Ok(mut content) = self.content.lock() {
            content.push_str(text);
        }
    }

    fn snapshot(&self) -> (String, String) {
        let content = self.content.lock().map(|value| value.clone()).unwrap_or_default();
        let reasoning = self.reasoning.lock().map(|value| value.clone()).unwrap_or_default();
        (content, reasoning)
    }

    fn mark_disconnected(&self) {
        self.disconnected.store(true, Ordering::SeqCst);
    }

    fn client_disconnected(&self) -> bool {
        self.disconnected.load(Ordering::SeqCst)
    }
}

pub async fn send_message(chat: Chat, input: SendMessageInput) -> laravel::Result<EventStream> {
    let provider = Provider::find_or_fail(chat.provider_id).await?;

    if !provider.enabled {
        laravel::abort!(422, "This provider is disabled.");
    }

    let user = create!(Message {
        chat: &chat,
        role: MessageRole::User,
        content: input.content.clone(),
        status: MessageStatus::Complete,
        meta: laravel::db::Json(json!({})),
    })
    .await?;

    let attach_result = accept_attachments(&chat, &user, input.files).await?;

    if input.content.trim().is_empty() && attach_result.accepted.is_empty() {
        user.delete().await?;
        laravel::abort!(422, "Message content or at least one usable attachment is required.");
    }

    let (attach_result, vision_omitted) = apply_vision_policy(&provider, &chat.model, attach_result).await?;

    // RF-14: after vision filtering, empty text + no usable attachments → same as RF-06.
    if input.content.trim().is_empty() && attach_result.accepted.is_empty() {
        rollback_user_message_attachments(&user).await?;
        user.delete().await?;
        laravel::abort!(422, "Message content or at least one usable attachment is required.");
    }

    let first_accepted_name = attach_result
        .accepted
        .first()
        .map(|attachment| attachment.original_name.clone());

    let mut omitted = attach_result.omitted;
    omitted.extend(vision_omitted);

    let mut assistant = create!(Message {
        chat: &chat,
        role: MessageRole::Assistant,
        content: String::new(),
        status: MessageStatus::Streaming,
        meta: laravel::db::Json(json!({})),
    })
    .await?;

    if chat.title == "New chat" || chat.title.is_empty() {
        let title = if !input.content.trim().is_empty() {
            input.content.chars().take(60).collect::<String>()
        } else if let Some(name) = first_accepted_name {
            name.chars().take(60).collect::<String>()
        } else {
            String::new()
        };

        let mut titled = chat.clone();
        update!(titled {
            title: if title.is_empty() { "New chat".into() } else { title },
        })
        .await?;
    }

    let vision_supported = matches!(
        resolve_model_vision(&provider, &chat.model).await,
        VisionKnowledge::Supports
    );

    let history = Message::query()
        .filter(Message::chat_id.eq(chat.id))
        .order_by(Message::id.asc())
        .get()
        .await?;

    let attachments_by_message = attachments_for_chat(chat.id).await?;

    let mut messages = Vec::new();
    if let Some(system_prompt) = chat.settings.system_prompt.clone() {
        if !system_prompt.is_empty() {
            messages.push(ChatCompletionMessage::text("system", system_prompt));
        }
    }

    for message in &history {
        if message.id == assistant.id {
            continue;
        }
        if message.status != MessageStatus::Complete {
            continue;
        }

        let role = match message.role {
            MessageRole::System => "system",
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::Tool => "tool",
        };

        let attachments = attachments_by_message
            .get(&message.id)
            .map(Vec::as_slice)
            .unwrap_or_default();

        let content = if message.role == MessageRole::User && !attachments.is_empty() {
            build_user_content(message, attachments, vision_supported).await?
        } else {
            use crate::services::llm::ChatCompletionContent;
            ChatCompletionContent::Text(message.content.clone())
        };

        messages.push(ChatCompletionMessage {
            role: role.into(),
            content,
        });
    }

    let request = ChatCompletionRequest {
        model: chat.model.clone(),
        messages,
        stream: true,
        temperature: chat.settings.temperature,
    };

    let llm = match provider.driver {
        ProviderDriver::OpenaiCompatible => {
            OpenaiCompatibleProvider::new(provider.base_url.clone(), provider.api_key.to_string())
        }
    };

    let notice_payload = attachment_notice_payload(&omitted, input.file_limit_exceeded);

    Ok(EventStream::channel(async move |sender| {
        if let Some(payload) = notice_payload {
            sender.send(Event::new("attachments", Json(payload))).await?;
        }

        sender
            .send(Event::new(
                "message",
                Json(json!({
                    "id": assistant.id,
                    "status": "streaming",
                })),
            ))
            .await?;

        let accumulators = StreamAccumulators::new();
        let stream_sender = sender.clone();

        let result = llm
            .stream_completion(request, {
                let accumulators = accumulators.clone();
                move |delta| {
                    let sender = stream_sender.clone();
                    let accumulators = accumulators.clone();
                    async move {
                        let (event, text) = match delta {
                            Delta::Content(text) => {
                                accumulators.push_content(&text);
                                ("delta", text)
                            }
                            Delta::Reasoning(text) => {
                                accumulators.push_reasoning(&text);
                                ("reasoning", text)
                            }
                        };

                        if sender
                            .send(Event::new(
                                event,
                                Json(json!({
                                    "id": assistant.id,
                                    "content": text,
                                })),
                            ))
                            .await
                            .is_err()
                        {
                            accumulators.mark_disconnected();
                        }

                        Ok(())
                    }
                }
            })
            .await;

        let (partial_content, reasoning) = accumulators.snapshot();
        let meta = message_meta(&reasoning);

        if accumulators.client_disconnected() {
            update!(assistant {
                content: partial_content.clone(),
                status: MessageStatus::Cancelled,
                meta: meta.clone(),
                error: None,
            })
            .await?;

            let _ = sender
                .send(Event::new(
                    "message",
                    Json(json!({
                        "id": assistant.id,
                        "status": "cancelled",
                        "content": partial_content,
                    })),
                ))
                .await;

            return Ok(());
        }

        match result {
            Ok(full) => {
                update!(assistant {
                    content: full.clone(),
                    status: MessageStatus::Complete,
                    meta: meta.clone(),
                    error: None,
                })
                .await?;

                sender
                    .send(Event::new(
                        "message",
                        Json(json!({
                            "id": assistant.id,
                            "status": "complete",
                            "content": full,
                        })),
                    ))
                    .await?;
            }
            Err(error) => {
                let message = error.to_string();
                update!(assistant {
                    content: partial_content,
                    status: MessageStatus::Error,
                    meta,
                    error: Some(message.clone()),
                })
                .await?;

                sender
                    .send(Event::new(
                        "message",
                        Json(json!({
                            "id": assistant.id,
                            "status": "error",
                            "error": message,
                        })),
                    ))
                    .await?;
            }
        }

        Ok(())
    }))
}

async fn rollback_user_message_attachments(user: &Message) -> laravel::Result<()> {
    let attachments = Attachment::query()
        .filter(Attachment::message_id.eq(user.id))
        .get()
        .await?;

    for attachment in attachments {
        delete_attachment_file(&attachment).await?;
        attachment.delete().await?;
    }

    Ok(())
}

async fn attachments_for_chat(chat_id: u64) -> laravel::Result<HashMap<u64, Vec<Attachment>>> {
    let rows = Attachment::query()
        .filter(Attachment::chat_id.eq(chat_id))
        .order_by(Attachment::id.asc())
        .get()
        .await?;

    let mut grouped: HashMap<u64, Vec<Attachment>> = HashMap::new();
    for attachment in rows {
        grouped.entry(attachment.message_id).or_default().push(attachment);
    }

    Ok(grouped)
}

async fn apply_vision_policy(
    provider: &Provider,
    model: &str,
    result: AcceptAttachmentsResult,
) -> laravel::Result<(AcceptAttachmentsResult, Vec<OmittedAttachment>)> {
    let vision = resolve_model_vision(provider, model).await;
    if matches!(vision, VisionKnowledge::Supports) {
        return Ok((result, Vec::new()));
    }

    let AcceptAttachmentsResult { accepted, omitted } = result;
    let mut vision_omitted = Vec::new();
    let mut kept = Vec::new();

    for attachment in accepted {
        if attachment.kind == AttachmentKind::Image {
            let mut row = attachment.clone();
            update!(row { sent_to_model: false }).await?;
            vision_omitted.push(OmittedAttachment {
                original_name: attachment.original_name,
                reason: OmitReason::NoVision,
            });
        } else {
            kept.push(attachment);
        }
    }

    Ok((
        AcceptAttachmentsResult {
            accepted: kept,
            omitted,
        },
        vision_omitted,
    ))
}

fn attachment_notice_payload(omitted: &[OmittedAttachment], file_limit_exceeded: bool) -> Option<Value> {
    if omitted.is_empty() && !file_limit_exceeded {
        return None;
    }

    Some(json!({
        "omitted": omitted.iter().map(|entry| json!({
            "name": entry.original_name,
            "reason": omit_reason_code(entry.reason),
        })).collect::<Vec<_>>(),
        "file_limit_exceeded": file_limit_exceeded,
    }))
}

#[cfg(test)]
mod tests {
    use super::message_meta;

    #[test]
    fn message_meta_persists_reasoning() {
        let meta = message_meta("pensando");
        assert_eq!(meta.0["reasoning"], "pensando");
    }

    #[test]
    fn message_meta_stays_empty_without_reasoning() {
        let meta = message_meta("");
        assert!(meta.0.as_object().unwrap().is_empty());
    }
}
