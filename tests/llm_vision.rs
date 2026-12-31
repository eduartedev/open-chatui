use app::models::ProviderModel;
use app::models::{Provider, ProviderModels, User};
use app::services::llm::{VisionKnowledge, list_openai_compatible_models, resolve_model_vision, vision_from_json};
use app::support::owner::LOCAL_OWNER_EMAIL;
use laravel::http::client;
use laravel::prelude::*;
use serde_json::json;

#[laravel::test]
async fn discover_models_include_vision_when_provider_reports_it(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "127.0.0.1:11434/*",
        client::response().json(json!({
            "data": [
                { "id": "llava", "capabilities": { "vision": true } },
                { "id": "qwen2.5", "capabilities": { "vision": false } },
            ]
        })),
    );

    let models = list_openai_compatible_models("http://127.0.0.1:11434", "none").await?;

    assert_eq!(
        models,
        vec![
            ProviderModel {
                name: "llava".into(),
                vision: Some(true),
            },
            ProviderModel {
                name: "qwen2.5".into(),
                vision: Some(false),
            },
        ]
    );

    Ok(())
}

#[test]
fn vision_from_json_reads_capabilities_block() {
    let entry = json!({ "capabilities": { "vision": true } });
    assert_eq!(vision_from_json(&entry), Some(VisionKnowledge::Supports));
}

#[test]
fn vision_from_json_is_unknown_without_signal() {
    let entry = json!({ "id": "plain" });
    assert_eq!(vision_from_json(&entry), None);
}

#[test]
fn vision_from_json_reads_strata_input_modalities() {
    let with_image = json!({
        "id": "strata",
        "architecture": {
            "input_modalities": ["text", "image"],
            "output_modalities": ["text"],
        },
    });
    assert_eq!(vision_from_json(&with_image), Some(VisionKnowledge::Supports));

    let text_only = json!({
        "architecture": { "input_modalities": ["text"] },
    });
    assert_eq!(vision_from_json(&text_only), Some(VisionKnowledge::DoesNotSupport));
}

#[test]
fn vision_from_json_reads_strata_props_modalities() {
    let props = json!({ "modalities": { "vision": true } });
    assert_eq!(vision_from_json(&props), Some(VisionKnowledge::Supports));

    let no_vision = json!({ "modalities": { "vision": false } });
    assert_eq!(vision_from_json(&no_vision), Some(VisionKnowledge::DoesNotSupport));
}

#[test]
fn vision_from_json_reads_ollama_show_style_capabilities() {
    let rana = json!({
        "capabilities": ["completion", "vision", "tools", "thinking"],
        "details": { "families": ["qwen35"] },
    });
    assert_eq!(vision_from_json(&rana), Some(VisionKnowledge::Supports));
}

#[test]
fn ollama_model_ids_equivalent_matches_latest_suffix() {
    use app::services::llm::ollama_model_ids_equivalent;

    assert!(ollama_model_ids_equivalent(
        "abliterant/qwen3.5-rana:latest",
        "abliterant/qwen3.5-rana"
    ));
}

#[laravel::test]
async fn resolve_model_vision_uses_cached_provider_entry(_app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| {
            provider.models(ProviderModels(vec![
                app::models::ProviderModel {
                    name: "llava".into(),
                    vision: Some(true),
                },
                app::models::ProviderModel {
                    name: "text-only".into(),
                    vision: Some(false),
                },
            ]))
        })
        .create()
        .await?;

    assert_eq!(
        resolve_model_vision(&provider, "llava").await,
        VisionKnowledge::Supports
    );
    assert_eq!(
        resolve_model_vision(&provider, "text-only").await,
        VisionKnowledge::DoesNotSupport
    );
    assert_eq!(
        resolve_model_vision(&provider, "unknown").await,
        VisionKnowledge::Unknown
    );

    Ok(())
}

#[laravel::test]
async fn resolve_model_vision_queries_local_models_list(_app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("http://127.0.0.1:11434/v1"))
        .create()
        .await?;

    let _http = client::fake().with(
        "127.0.0.1:11434/*",
        client::response().json(json!({
            "data": [{ "id": "llava", "capabilities": { "vision": true } }],
        })),
    );

    assert_eq!(
        resolve_model_vision(&provider, "llava").await,
        VisionKnowledge::Supports
    );

    Ok(())
}

#[laravel::test]
async fn resolve_model_vision_reads_ollama_show_when_models_list_is_sparse(_app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("http://127.0.0.1:11434/v1"))
        .create()
        .await?;

    let _http = client::fake()
        .with(
            "127.0.0.1:11434/v1/models",
            client::response().json(json!({
                "data": [{ "id": "abliterant/qwen3.5-rana:latest", "object": "model" }],
            })),
        )
        .with(
            "127.0.0.1:11434/api/show",
            client::response().json(json!({
                "capabilities": ["completion", "vision", "tools", "thinking"],
            })),
        );

    assert_eq!(
        resolve_model_vision(&provider, "abliterant/qwen3.5-rana").await,
        VisionKnowledge::Supports
    );

    Ok(())
}

#[laravel::test]
async fn resolve_model_vision_reads_strata_models_list_input_modalities(_app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("http://127.0.0.1:8080/v1"))
        .create()
        .await?;

    let _http = client::fake()
        .with(
            "127.0.0.1:8080/v1/models",
            client::response().json(json!({
                "object": "list",
                "data": [{
                    "id": "strata",
                    "architecture": {
                        "input_modalities": ["text", "image"],
                        "output_modalities": ["text"],
                    },
                }],
            })),
        )
        .with(
            "127.0.0.1:8080/props",
            client::response().json(json!({ "modalities": { "vision": false } })),
        );

    assert_eq!(
        resolve_model_vision(&provider, "strata").await,
        VisionKnowledge::Supports
    );

    Ok(())
}

#[laravel::test]
async fn resolve_model_vision_reads_strata_props_when_models_list_has_no_modalities(
    _app: Application,
) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("http://127.0.0.1:8080/v1"))
        .create()
        .await?;

    let _http = client::fake()
        .with(
            "127.0.0.1:8080/v1/models",
            client::response().json(json!({
                "object": "list",
                "data": [{ "id": "strata" }],
            })),
        )
        .with(
            "127.0.0.1:8080/api/show",
            client::response().status(404).json(json!({ "error": "not found" })),
        )
        .with(
            "127.0.0.1:8080/props?model=strata",
            client::response().json(json!({ "modalities": { "vision": true } })),
        );

    assert_eq!(
        resolve_model_vision(&provider, "strata").await,
        VisionKnowledge::Supports
    );

    Ok(())
}
