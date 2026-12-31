mod model_vision;
mod openai_compatible;

pub use model_vision::{VisionKnowledge, ollama_model_ids_equivalent, resolve_model_vision, vision_from_json};
pub use openai_compatible::{OpenaiCompatibleProvider, list_openai_compatible_models};

/// OpenAI-compatible APIs (Ollama, Strata, OpenAI, etc.) expect `{base}/v1/chat/completions`.
pub fn normalize_openai_compatible_base_url(url: impl Into<String>) -> String {
    let url = url.into().trim().trim_end_matches('/').to_string();
    if url.ends_with("/v1") { url } else { format!("{url}/v1") }
}

#[cfg(test)]
mod tests {
    use super::normalize_openai_compatible_base_url;

    #[test]
    fn normalize_appends_v1_for_ollama_host() {
        assert_eq!(
            normalize_openai_compatible_base_url("http://127.0.0.1:11434"),
            "http://127.0.0.1:11434/v1"
        );
    }

    #[test]
    fn normalize_leaves_full_openai_url() {
        assert_eq!(
            normalize_openai_compatible_base_url("https://api.openai.com/v1/"),
            "https://api.openai.com/v1"
        );
    }
}

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChatCompletionContent {
    Text(String),
    Parts(Vec<ChatCompletionPart>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatCompletionPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "image_url")]
    ImageUrl { image_url: ImageUrlDetail },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageUrlDetail {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionMessage {
    pub role: String,
    pub content: ChatCompletionContent,
}

impl ChatCompletionMessage {
    pub fn text(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: ChatCompletionContent::Text(content.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delta {
    Content(String),
    Reasoning(String),
}

#[derive(Debug, Clone)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatCompletionMessage>,
    pub stream: bool,
    pub temperature: Option<f64>,
}

#[derive(Debug, Error)]
pub enum LlmError {
    #[error(transparent)]
    Http(#[from] laravel::http::client::Error),
    #[error("{0}")]
    Message(String),
}

pub type LlmResult<T> = Result<T, LlmError>;

pub trait LlmProvider {
    fn complete(&self, request: ChatCompletionRequest) -> impl std::future::Future<Output = LlmResult<String>> + Send;

    fn stream_completion<F, Fut>(
        &self,
        request: ChatCompletionRequest,
        on_delta: F,
    ) -> impl std::future::Future<Output = LlmResult<String>> + Send
    where
        F: FnMut(Delta) -> Fut + Send,
        Fut: std::future::Future<Output = laravel::Result<()>> + Send;
}
