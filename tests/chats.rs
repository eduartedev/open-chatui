use app::models::{Chat, ChatSettings, Message, MessageRole, MessageStatus, Provider, User};
use app::support::owner::LOCAL_OWNER_EMAIL;
use laravel::http::client;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn guests_can_create_and_list_chats_as_local_owner(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory().for_(Provider::user, &owner).create().await?;

    app.post("/chats")
        .json(json!({
            "provider_id": provider.id,
            "model": "strata",
            "title": "Primero",
        }))
        .await
        .assert_redirect();

    let chat = Chat::query().filter(Chat::user_id.eq(owner.id)).first_or_fail().await?;
    assert_eq!(chat.title, "Primero");
    assert_eq!(chat.model, "strata");

    app.get("/chats")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Chats/Index")
        .has("chats")
        .has("providers");

    app.get(format!("/chats/{}", chat.id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Chats/Show")
        .equals("chat.id", chat.id);

    Ok(())
}

#[laravel::test]
async fn users_cannot_view_another_owners_chat(app: Application) -> laravel::Result<()> {
    let other = User::factory().create().await?;
    let chat = Chat::factory().recycle(&other).create().await?;

    app.get(format!("/chats/{}", chat.id)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn deleting_a_chat_removes_it(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let chat = Chat::factory().recycle(&owner).create().await?;

    app.delete(format!("/chats/{}", chat.id))
        .await
        .assert_redirect_to("/chats");

    assert!(Chat::find(chat.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn sending_a_message_streams_and_persists_assistant(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("https://api.openai.com/v1").api_key("sk-test"))
        .create()
        .await?;
    let chat = Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .create()
        .await?;

    let http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\" mundo\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "Hola IA" }))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/event-stream")
        .assert_see("Hola")
        .assert_see("mundo");

    http.assert_sent(|request| {
        request.url().contains("/chat/completions") && request.method() == laravel::http::Method::POST
    });

    let messages = Message::query()
        .filter(Message::chat_id.eq(chat.id))
        .order_by(Message::id.asc())
        .get()
        .await?;

    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].content, "Hola IA");
    assert_eq!(messages[0].status, MessageStatus::Complete);
    assert_eq!(messages[1].content, "Hola mundo");
    assert_eq!(messages[1].status, MessageStatus::Complete);

    Ok(())
}

#[laravel::test]
async fn failed_llm_marks_assistant_as_error(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("https://api.openai.com/v1"))
        .create()
        .await?;
    let chat = Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .create()
        .await?;

    let _http = client::fake().with("api.openai.com/*", 500);

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "boom" }))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/event-stream");

    let assistant = Message::query()
        .filter(Message::chat_id.eq(chat.id) & Message::role.eq(MessageRole::Assistant))
        .first_or_fail()
        .await?;

    assert_eq!(assistant.status, MessageStatus::Error);
    assert!(assistant.error.is_some());

    Ok(())
}

async fn chat_for_fake_provider() -> laravel::Result<Chat> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("https://api.openai.com/v1"))
        .create()
        .await?;

    Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .create()
        .await
}

#[laravel::test]
async fn reasoning_is_streamed_separately_and_not_saved_as_content(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;

    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"pensando\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "hi" }))
        .await
        .assert_ok()
        .assert_see("event: reasoning")
        .assert_see("pensando")
        .assert_see("event: delta");

    let assistant = Message::query()
        .filter(Message::chat_id.eq(chat.id) & Message::role.eq(MessageRole::Assistant))
        .first_or_fail()
        .await?;

    assert_eq!(assistant.content, "Hola");
    assert_eq!(assistant.status, MessageStatus::Complete);
    assert_eq!(assistant.meta.0["reasoning"], "pensando");

    Ok(())
}

#[laravel::test]
async fn chat_temperature_is_sent_to_the_llm(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| provider.base_url("https://api.openai.com/v1"))
        .create()
        .await?;
    let chat = Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .state(|chat, _| {
            chat.settings(ChatSettings {
                temperature: Some(0.35),
                ..ChatSettings::default()
            })
        })
        .create()
        .await?;

    let http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "Hola" }))
        .await
        .assert_ok();

    http.assert_sent(|request| request.data()["temperature"] == json!(0.35));

    Ok(())
}

#[laravel::test]
async fn owners_can_update_chat_settings(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory().for_(Provider::user, &owner).create().await?;
    let chat = Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .create()
        .await?;

    app.patch(format!("/chats/{}", chat.id))
        .json(json!({
            "title": "Renombrado",
            "model": "gpt-4o-mini",
            "system_prompt": "Eres útil.",
            "temperature": 0.8,
        }))
        .await
        .assert_redirect();

    let chat = Chat::find_or_fail(chat.id).await?;
    assert_eq!(chat.title, "Renombrado");
    assert_eq!(chat.model, "gpt-4o-mini");
    assert_eq!(chat.settings.system_prompt.as_deref(), Some("Eres útil."));
    assert_eq!(chat.settings.temperature, Some(0.8));

    Ok(())
}

#[laravel::test]
async fn users_cannot_update_another_owners_chat(app: Application) -> laravel::Result<()> {
    let other = User::factory().create().await?;
    let chat = Chat::factory().recycle(&other).create().await?;

    app.patch(format!("/chats/{}", chat.id))
        .json(json!({ "title": "Hack" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn reasoning_only_response_is_marked_as_error(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;

    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"pensando\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "hi" }))
        .await
        .assert_ok();

    let assistant = Message::query()
        .filter(Message::chat_id.eq(chat.id) & Message::role.eq(MessageRole::Assistant))
        .first_or_fail()
        .await?;

    assert_eq!(assistant.status, MessageStatus::Error);
    assert!(assistant.content.is_empty());
    assert!(assistant.error.is_some());

    Ok(())
}
