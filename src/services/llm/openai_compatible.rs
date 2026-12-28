use laravel::http::client;
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use super::{ChatCompletionRequest, Delta, LlmError, LlmProvider, LlmResult, normalize_openai_compatible_base_url};

pub struct OpenaiCompatibleProvider {
    base_url: String,
    api_key: String,
}

pub async fn list_openai_compatible_models(
    base_url: impl Into<String>,
    api_key: impl Into<String>,
) -> LlmResult<Vec<String>> {
    let base = normalize_openai_compatible_base_url(base_url);
    let api_key = api_key.into();
    let url = format!("{base}/models");

    let mut request = client::get(url).timeout(2.minutes());
    if !api_key.is_empty() && api_key != "none" {
        request = request.token(&api_key);
    }

    let response = request.ensure_successful().send().await?;
    let body: Value = response.json()?;

    let mut models: Vec<String> = body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["id"].as_str().map(str::to_string))
        .collect();

    models.sort_by(|left, right| left.to_ascii_lowercase().cmp(&right.to_ascii_lowercase()));
    models.dedup();

    Ok(models)
}

impl OpenaiCompatibleProvider {
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            base_url: normalize_openai_compatible_base_url(base_url),
            api_key: api_key.into(),
        }
    }

    fn completions_url(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    fn payload(request: &ChatCompletionRequest) -> Value {
        let mut body = json!({
            "model": request.model,
            "stream": request.stream,
            "messages": request.messages.iter().map(|message| {
                json!({
                    "role": message.role,
                    "content": message.content,
                })
            }).collect::<Vec<_>>(),
        });

        if let Some(temperature) = request.temperature {
            body["temperature"] = json!(temperature);
        }

        body
    }

    fn apply_auth(&self, request: client::PendingRequest) -> client::PendingRequest {
        if self.api_key.is_empty() || self.api_key == "none" {
            request
        } else {
            request.token(&self.api_key)
        }
    }

    /// Local LLMs (Ollama, Strata) may need minutes before the first token.
    fn apply_llm_timeouts(&self, request: client::PendingRequest, streaming: bool) -> client::PendingRequest {
        let request = self.apply_auth(request);
        if streaming {
            request.timeout(0.seconds())
        } else {
            request.timeout(20.minutes())
        }
    }
}

impl LlmProvider for OpenaiCompatibleProvider {
    async fn complete(&self, request: ChatCompletionRequest) -> LlmResult<String> {
        let mut request = request;
        request.stream = false;

        let response = self
            .apply_llm_timeouts(client::post(self.completions_url()), false)
            .json(Self::payload(&request))
            .ensure_successful()
            .send()
            .await?;

        let body: Value = response.json()?;
        let content = body["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        Ok(content)
    }

    async fn stream_completion<F, Fut>(&self, request: ChatCompletionRequest, mut on_delta: F) -> LlmResult<String>
    where
        F: FnMut(Delta) -> Fut + Send,
        Fut: std::future::Future<Output = laravel::Result<()>> + Send,
    {
        let mut request = request;
        request.stream = true;

        let mut events = self
            .apply_llm_timeouts(client::post(self.completions_url()), true)
            .json(Self::payload(&request))
            .ensure_successful()
            .stream()
            .await?
            .events();

        let mut assembled = String::new();

        while let Some(event) = events.try_next().await? {
            let data = event.data();
            if data == "[DONE]" {
                break;
            }

            let delta: Value = match serde_json::from_str(data) {
                Ok(value) => value,
                Err(_) => continue,
            };

            let chunk = &delta["choices"][0]["delta"];

            if let Some(reasoning) = chunk["reasoning_content"].as_str().filter(|text| !text.is_empty()) {
                on_delta(Delta::Reasoning(reasoning.to_string()))
                    .await
                    .map_err(|error| LlmError::Message(error.to_string()))?;
            }

            if let Some(content) = chunk["content"].as_str().filter(|text| !text.is_empty()) {
                assembled.push_str(content);
                on_delta(Delta::Content(content.to_string()))
                    .await
                    .map_err(|error| LlmError::Message(error.to_string()))?;
            }
        }

        if assembled.is_empty() {
            return Err(LlmError::Message(
                "The model returned no answer (it may have run out of tokens while thinking).".into(),
            ));
        }

        Ok(assembled)
    }
}
