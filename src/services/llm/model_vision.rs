use laravel::http::client;
use laravel::time::ToSpan;
use serde_json::Value;

use crate::models::{Provider, ProviderModel};
use crate::support::local_llm_url::ensure_local_llm_base_url;

use super::{LlmResult, normalize_openai_compatible_base_url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisionKnowledge {
    Supports,
    DoesNotSupport,
    Unknown,
}

pub async fn resolve_model_vision(provider: &Provider, model: &str) -> VisionKnowledge {
    if let Some(cached) = cached_vision(provider, model) {
        return cached;
    }

    if ensure_local_llm_base_url(&provider.base_url).is_err() {
        return VisionKnowledge::Unknown;
    }

    query_live_model_vision(&provider.base_url, provider.api_key.as_ref(), model).await
}

fn cached_vision(provider: &Provider, model: &str) -> Option<VisionKnowledge> {
    let entry = provider.models.iter().find(|entry| entry.name == model)?;

    match entry.vision {
        Some(true) => Some(VisionKnowledge::Supports),
        Some(false) => Some(VisionKnowledge::DoesNotSupport),
        None => None,
    }
}

async fn query_live_model_vision(
    base_url: &str,
    api_key: &str,
    model: &str,
) -> VisionKnowledge {
    match fetch_vision_from_models_list(base_url, api_key, model).await {
        Ok(VisionKnowledge::Unknown) => fetch_ollama_show_vision(base_url, api_key, model).await,
        Ok(other) => other,
        Err(_) => fetch_ollama_show_vision(base_url, api_key, model).await,
    }
}

async fn fetch_vision_from_models_list(
    base_url: &str,
    api_key: &str,
    model: &str,
) -> LlmResult<VisionKnowledge> {
    let base = normalize_openai_compatible_base_url(base_url);
    let url = format!("{base}/models");

    let mut request = client::get(url).timeout(2.minutes());
    if !api_key.is_empty() && api_key != "none" {
        request = request.token(api_key);
    }

    let response = request.ensure_successful().send().await?;
    let body: Value = response.json()?;

    let Some(data) = body["data"].as_array() else {
        return Ok(VisionKnowledge::Unknown);
    };

    for entry in data {
        let Some(id) = entry["id"].as_str() else {
            continue;
        };

        if id != model {
            continue;
        }

        return Ok(vision_from_json(entry).unwrap_or(VisionKnowledge::Unknown));
    }

    Ok(VisionKnowledge::Unknown)
}

async fn fetch_ollama_show_vision(base_url: &str, api_key: &str, model: &str) -> VisionKnowledge {
    let base = normalize_openai_compatible_base_url(base_url);
    let Some(host_base) = base.strip_suffix("/v1") else {
        return VisionKnowledge::Unknown;
    };

    let url = format!("{host_base}/api/show");
    let mut request = client::post(url)
        .timeout(2.minutes())
        .json(serde_json::json!({ "model": model }));

    if !api_key.is_empty() && api_key != "none" {
        request = request.token(api_key);
    }

    let Ok(response) = request.ensure_successful().send().await else {
        return VisionKnowledge::Unknown;
    };

    let Ok(body) = response.json::<Value>() else {
        return VisionKnowledge::Unknown;
    };

    vision_from_json(&body).unwrap_or(VisionKnowledge::Unknown)
}

pub fn vision_from_json(entry: &Value) -> Option<VisionKnowledge> {
    if let Some(capabilities) = entry.get("capabilities") {
        if let Some(vision) = capabilities.get("vision").and_then(Value::as_bool) {
            return Some(if vision {
                VisionKnowledge::Supports
            } else {
                VisionKnowledge::DoesNotSupport
            });
        }
    }

    entry.get("vision").and_then(Value::as_bool).map(|vision| {
        if vision {
            VisionKnowledge::Supports
        } else {
            VisionKnowledge::DoesNotSupport
        }
    })
}

pub fn provider_model_from_list_entry(entry: &Value) -> Option<ProviderModel> {
    let name = entry["id"].as_str().or_else(|| entry["name"].as_str())?;
    let vision = match vision_from_json(entry) {
        Some(VisionKnowledge::Supports) => Some(true),
        Some(VisionKnowledge::DoesNotSupport) => Some(false),
        Some(VisionKnowledge::Unknown) | None => None,
    };

    Some(ProviderModel {
        name: name.to_string(),
        vision,
    })
}