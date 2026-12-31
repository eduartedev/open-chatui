use laravel::http::client;
use laravel::stream::TryStreamExt;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use crate::models::ProviderModel;

use super::model_vision::{enrich_models_vision_from_ollama_show, provider_model_from_list_entry};
use super::{ChatCompletionRequest, Delta, LlmError, LlmProvider, LlmResult, normalize_openai_compatible_base_url};
use crate::support::local_llm_url::ensure_local_llm_base_url;

pub struct OpenaiCompatibleProvider {
    base_url: String,
    api_key: String,
}

pub async fn list_openai_compatible_models(
    base_url: impl Into<String>,
    api_key: impl Into<String>,
) -> LlmResult<Vec<ProviderModel>> {
    let base = normalize_openai_compatible_base_url(base_url);
    let api_key = api_key.into();
    let url = format!("{base}/models");

    let mut request = client::get(url).timeout(2.minutes());
    if !api_key.is_empty() && api_key != "none" {
        request = request.token(&api_key);
    }

    let response = request.ensure_successful().send().await?;
    let body: Value = response.json()?;

    let mut models: Vec<ProviderModel> = body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(provider_model_from_list_entry)
        .collect();

    models.sort_by(|left, right| left.name.to_ascii_lowercase().cmp(&right.name.to_ascii_lowercase()));
    models.dedup_by(|left, right| left.name == right.name);

    if ensure_local_llm_base_url(&base).is_ok() {
        enrich_models_vision_from_ollama_show(&base, &api_key, &mut models).await;
    }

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
            "messages": request
                .messages
                .iter()
                .map(|message| {
                    json!({
                        "role": message.role,
                        "content": message.content,
                    })
                })
                .collect::<Vec<_>>(),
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::OpenaiCompatibleProvider;
    use crate::services::llm::{
        ChatCompletionContent, ChatCompletionMessage, ChatCompletionPart, ChatCompletionRequest, ImageUrlDetail,
    };

    #[test]
    fn payload_serializes_multipart_user_message_with_image() {
        let request = ChatCompletionRequest {
            model: "vision-model".into(),
            stream: true,
            temperature: None,
            messages: vec![ChatCompletionMessage {
                role: "user".into(),
                content: ChatCompletionContent::Parts(vec![
                    ChatCompletionPart::Text {
                        text: "What is this?".into(),
                    },
                    ChatCompletionPart::ImageUrl {
                        image_url: ImageUrlDetail {
                            url: "data:image/png;base64,abc".into(),
                        },
                    },
                ]),
            }],
        };

        let body = OpenaiCompatibleProvider::payload(&request);
        let messages = body["messages"].as_array().expect("messages array");
        let content = &messages[0]["content"];
        assert!(content.is_array());
        assert_eq!(content[0]["type"], "text");
        assert_eq!(content[1]["type"], "image_url");
        assert_eq!(content[1]["image_url"]["url"], "data:image/png;base64,abc");
        assert_eq!(body["model"], json!("vision-model"));
    }
}
