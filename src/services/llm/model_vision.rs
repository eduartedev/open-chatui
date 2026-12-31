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
    let local = ensure_local_llm_base_url(&provider.base_url).is_ok();

    if local {
        let live = query_live_model_vision(&provider.base_url, provider.api_key.as_ref(), model).await;
        if live != VisionKnowledge::Unknown {
            return live;
        }
    }

    if let Some(cached) = cached_vision(provider, model) {
        return cached;
    }

    VisionKnowledge::Unknown
}

fn cached_vision(provider: &Provider, model: &str) -> Option<VisionKnowledge> {
    let entry = provider
        .models
        .iter()
        .find(|entry| ollama_model_ids_equivalent(&entry.name, model))?;

    match entry.vision {
        Some(true) => Some(VisionKnowledge::Supports),
        Some(false) => Some(VisionKnowledge::DoesNotSupport),
        None => None,
    }
}

async fn query_live_model_vision(base_url: &str, api_key: &str, model: &str) -> VisionKnowledge {
    match fetch_vision_from_models_list(base_url, api_key, model).await {
        Ok(VisionKnowledge::Unknown) => {}
        Ok(other) => return other,
        Err(_) => {}
    }

    let ollama = fetch_ollama_show_vision(base_url, api_key, model).await;
    if ollama != VisionKnowledge::Unknown {
        return ollama;
    }

    fetch_strata_props_vision(base_url, api_key, model).await
}

async fn fetch_vision_from_models_list(base_url: &str, api_key: &str, model: &str) -> LlmResult<VisionKnowledge> {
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
        if !model_list_entry_matches(entry, model) {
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

async fn fetch_strata_props_vision(base_url: &str, api_key: &str, model: &str) -> VisionKnowledge {
    let base = normalize_openai_compatible_base_url(base_url);
    let Some(host_base) = base.strip_suffix("/v1") else {
        return VisionKnowledge::Unknown;
    };

    let url = format!("{host_base}/props?model={}", percent_encode_model_query(model));
    let mut request = client::get(url).timeout(2.minutes());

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

fn percent_encode_model_query(model: &str) -> String {
    let mut encoded = String::with_capacity(model.len());
    for byte in model.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b':' | b'/' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

pub async fn enrich_models_vision_from_ollama_show(base_url: &str, api_key: &str, models: &mut [ProviderModel]) {
    for model in models.iter_mut() {
        if model.vision.is_some() {
            continue;
        }

        let knowledge = fetch_ollama_show_vision(base_url, api_key, &model.name).await;
        let knowledge = if knowledge == VisionKnowledge::Unknown {
            fetch_strata_props_vision(base_url, api_key, &model.name).await
        } else {
            knowledge
        };

        model.vision = match knowledge {
            VisionKnowledge::Supports => Some(true),
            VisionKnowledge::DoesNotSupport => Some(false),
            VisionKnowledge::Unknown => None,
        };
    }
}

fn model_list_entry_matches(entry: &Value, model: &str) -> bool {
    let Some(id) = entry["id"].as_str() else {
        return false;
    };

    if ollama_model_ids_equivalent(id, model) {
        return true;
    }

    if let Some(alias_of) = entry["alias_of"].as_str() {
        return ollama_model_ids_equivalent(alias_of, model) || id == model;
    }

    false
}

/// Ollama lists `owner/name:tag` while chats often use `owner/name` or `:latest`.
pub fn ollama_model_ids_equivalent(left: &str, right: &str) -> bool {
    let left = left.trim();
    let right = right.trim();

    if left == right {
        return true;
    }

    if format!("{left}:latest") == right || left == format!("{right}:latest") {
        return true;
    }

    normalize_ollama_model_id(left) == normalize_ollama_model_id(right)
}

fn normalize_ollama_model_id(model: &str) -> String {
    let model = model.trim();
    let Some((name, tag)) = model.rsplit_once(':') else {
        return model.to_string();
    };

    if tag == "latest" {
        name.to_string()
    } else {
        model.to_string()
    }
}

pub fn vision_from_json(entry: &Value) -> Option<VisionKnowledge> {
    if let Some(capabilities) = entry.get("capabilities") {
        match capabilities {
            Value::Object(map) => {
                if let Some(vision) = map.get("vision").and_then(Value::as_bool) {
                    return Some(if vision {
                        VisionKnowledge::Supports
                    } else {
                        VisionKnowledge::DoesNotSupport
                    });
                }
            }
            Value::Array(items) => {
                if items.iter().any(|value| value.as_str() == Some("vision")) {
                    return Some(VisionKnowledge::Supports);
                }

                if !items.is_empty() {
                    return Some(VisionKnowledge::DoesNotSupport);
                }
            }
            _ => {}
        }
    }

    if let Some(families) = entry.pointer("/details/families").and_then(Value::as_array) {
        if families.iter().any(|value| value.as_str() == Some("clip")) {
            return Some(VisionKnowledge::Supports);
        }
    }

    if let Some(modalities) = entry
        .pointer("/architecture/input_modalities")
        .or_else(|| entry.get("input_modalities"))
    {
        if let Some(knowledge) = vision_from_input_modalities(modalities) {
            return Some(knowledge);
        }
    }

    if let Some(vision) = entry.pointer("/modalities/vision").and_then(Value::as_bool) {
        return Some(if vision {
            VisionKnowledge::Supports
        } else {
            VisionKnowledge::DoesNotSupport
        });
    }

    entry.get("vision").and_then(Value::as_bool).map(|vision| {
        if vision {
            VisionKnowledge::Supports
        } else {
            VisionKnowledge::DoesNotSupport
        }
    })
}

fn vision_from_input_modalities(modalities: &Value) -> Option<VisionKnowledge> {
    let items = modalities.as_array()?;

    if items.iter().any(|value| value.as_str() == Some("image")) {
        return Some(VisionKnowledge::Supports);
    }

    if items.iter().any(|value| value.as_str() == Some("text")) {
        return Some(VisionKnowledge::DoesNotSupport);
    }

    None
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

#[cfg(test)]
mod tests {
    use super::{VisionKnowledge, ollama_model_ids_equivalent, vision_from_json};
    use serde_json::json;

    #[test]
    fn ollama_model_ids_match_latest_tag() {
        assert!(ollama_model_ids_equivalent(
            "abliterant/qwen3.5-rana:latest",
            "abliterant/qwen3.5-rana"
        ));
    }

    #[test]
    fn vision_from_json_reads_ollama_capabilities_array() {
        let entry = json!({ "capabilities": ["completion", "vision", "tools"] });
        assert_eq!(vision_from_json(&entry), Some(VisionKnowledge::Supports));

        let text_only = json!({ "capabilities": ["completion", "tools"] });
        assert_eq!(vision_from_json(&text_only), Some(VisionKnowledge::DoesNotSupport));
    }

    #[test]
    fn vision_from_json_reads_strata_modalities_object() {
        let entry = json!({ "modalities": { "vision": true } });
        assert_eq!(vision_from_json(&entry), Some(VisionKnowledge::Supports));
    }
}
