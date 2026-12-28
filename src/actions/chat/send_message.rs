use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use laravel::db;
use laravel::http::Json;
use laravel::http::sse::{Event, EventStream};
use laravel::model::{create, update};
use serde_json::{Value, json};

use crate::models::{Chat, Message, MessageRole, MessageStatus, Provider, ProviderDriver};
use crate::services::llm::{
    ChatCompletionMessage, ChatCompletionRequest, Delta, LlmProvider, OpenaiCompatibleProvider,
};

fn message_meta(reasoning: &str) -> db::Json<Value> {
    if reasoning.is_empty() {
        db::Json(json!({}))
    } else {
        db::Json(json!({ "reasoning": reasoning }))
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

pub async fn send_message(chat: Chat, content: String) -> laravel::Result<EventStream> {
    let provider = Provider::find_or_fail(chat.provider_id).await?;

    if !provider.enabled {
        laravel::abort!(422, "This provider is disabled.");
    }

    create!(Message {
        chat: &chat,
        role: MessageRole::User,
        content: content.clone(),
        status: MessageStatus::Complete,
        meta: laravel::db::Json(json!({})),
    })
    .await?;

    let mut assistant = create!(Message {
        chat: &chat,
        role: MessageRole::Assistant,
        content: String::new(),
        status: MessageStatus::Streaming,
        meta: laravel::db::Json(json!({})),
    })
    .await?;

    if chat.title == "New chat" || chat.title.is_empty() {
        let title = content.chars().take(60).collect::<String>();
        let mut titled = chat.clone();
        update!(titled {
            title: if title.is_empty() { "New chat".into() } else { title },
        })
        .await?;
    }

    let history = Message::query()
        .filter(Message::chat_id.eq(chat.id))
        .order_by(Message::id.asc())
        .get()
        .await?;

    let mut messages = Vec::new();
    if let Some(system_prompt) = chat.settings.system_prompt.clone() {
        if !system_prompt.is_empty() {
            messages.push(ChatCompletionMessage {
                role: "system".into(),
                content: system_prompt,
            });
        }
    }

    for message in history {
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

        messages.push(ChatCompletionMessage {
            role: role.into(),
            content: message.content,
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

    Ok(EventStream::channel(async move |sender| {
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
