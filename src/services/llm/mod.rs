mod openai_compatible;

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
pub struct ChatCompletionMessage {
    pub role: String,
    pub content: String,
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
