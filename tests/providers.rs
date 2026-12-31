use app::models::{Provider, ProviderModel, User};
use app::support::owner::LOCAL_OWNER_EMAIL;
use laravel::http::client;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn local_owner_can_create_and_list_providers(app: Application) -> laravel::Result<()> {
    app.post("/settings/providers")
        .json(json!({
            "name": "Strata",
            "base_url": "http://127.0.0.1:8080/v1",
            "api_key": "none",
            "models": "strata, local-model",
            "enabled": true,
        }))
        .await
        .assert_redirect_to("/settings/providers");

    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;

    let provider = Provider::query()
        .filter(Provider::user_id.eq(owner.id))
        .first_or_fail()
        .await?;

    assert_eq!(provider.name, "Strata");
    assert_eq!(provider.base_url, "http://127.0.0.1:8080/v1");
    assert_eq!(
        &*provider.models,
        &[
            ProviderModel {
                name: "strata".into(),
                vision: None,
            },
            ProviderModel {
                name: "local-model".into(),
                vision: None,
            },
        ][..],
    );
    assert!(provider.capabilities.streaming);

    app.get("/settings/providers")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Providers/Index")
        .has("providers")
        .missing("providers.0.api_key");

    let value = serde_json::to_value(&provider)?;
    assert!(value.get("api_key").is_none());

    Ok(())
}

#[laravel::test]
async fn provider_base_url_is_normalized_to_include_v1(app: Application) -> laravel::Result<()> {
    app.post("/settings/providers")
        .json(json!({
            "name": "Ollama",
            "base_url": "http://127.0.0.1:11434",
            "models": "llama3.2",
        }))
        .await
        .assert_redirect_to("/settings/providers");

    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::query()
        .filter(Provider::user_id.eq(owner.id) & Provider::name.eq("Ollama"))
        .first_or_fail()
        .await?;

    assert_eq!(provider.base_url, "http://127.0.0.1:11434/v1");

    Ok(())
}

#[laravel::test]
async fn discover_models_lists_ids_from_local_openai_compatible_server(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "127.0.0.1:11434/*",
        client::response().json(json!({
            "data": [
                { "id": "llama3.2" },
                { "id": "qwen2.5", "capabilities": { "vision": false } },
            ]
        })),
    );

    app.post("/settings/providers/discover-models")
        .json(json!({ "base_url": "http://127.0.0.1:11434" }))
        .await
        .assert_ok()
        .assert_json(&json!({
            "models": [
                { "name": "llama3.2" },
                { "name": "qwen2.5", "vision": false },
            ],
        }));

    Ok(())
}

#[laravel::test]
async fn discover_models_rejects_public_hosts(app: Application) -> laravel::Result<()> {
    app.post("/settings/providers/discover-models")
        .json(json!({ "base_url": "https://api.openai.com/v1" }))
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn provider_update_keeps_api_key_when_blank(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.api_key("sk-original"))
        .create()
        .await?;

    app.put(format!("/settings/providers/{}", provider.id))
        .json(json!({
            "name": "Renamed",
            "api_key": "",
        }))
        .await
        .assert_redirect_to("/settings/providers");

    let reloaded = Provider::find_or_fail(provider.id).await?;
    assert_eq!(reloaded.name, "Renamed");
    assert_eq!(&*reloaded.api_key, "sk-original");

    Ok(())
}
