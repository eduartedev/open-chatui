use app::models::{
    Attachment, Chat, ChatSettings, Message, MessageRole, MessageStatus, Provider, ProviderModel, ProviderModels, User,
};
use app::support::owner::LOCAL_OWNER_EMAIL;
use laravel::http::client;
use laravel::http::client::Attachment as Upload;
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

const MB: usize = 1024 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc\xf8\x0f\x00\x00\x01\x01\x00\x05\x18\xd8N\x00\x00\x00\x00IEND\xaeB`\x82";

#[laravel::test]
async fn multipart_upload_above_default_limit_is_not_rejected(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .form([("content", "")])
        .attach("attachments[]", Upload::from_data(vec![b'a'; 17 * MB], "large.txt"))
        .await
        .assert_ok()
        .assert_header_contains("content-type", "text/event-stream");

    Ok(())
}

#[laravel::test]
async fn empty_message_without_attachments_is_rejected(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
    let before = Message::query().filter(Message::chat_id.eq(chat.id)).count().await?;

    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "   " }))
        .await
        .assert_status(422);

    let after = Message::query().filter(Message::chat_id.eq(chat.id)).count().await?;
    assert_eq!(before, after);

    Ok(())
}

#[laravel::test]
async fn message_with_only_txt_attachment_is_accepted(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .form([("content", "")])
        .attach("attachments[]", Upload::from_data("hola desde archivo", "nota.txt"))
        .await
        .assert_ok();

    let user = Message::query()
        .filter(Message::chat_id.eq(chat.id) & Message::role.eq(MessageRole::User))
        .first_or_fail()
        .await?;
    assert!(user.content.is_empty());
    app.assert_database_has(
        "attachments",
        json!({ "message_id": user.id, "original_name": "nota.txt" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn content_over_32000_chars_is_rejected(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
    app.post(format!("/chats/{}/messages", chat.id))
        .json(json!({ "content": "x".repeat(32_001) }))
        .await
        .assert_status(422);

    Ok(())
}

#[laravel::test]
async fn new_chat_title_comes_from_first_attachment_name(app: Application) -> laravel::Result<()> {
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
        .state(|chat, _| chat.title("New chat"))
        .create()
        .await?;

    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .form([("content", "")])
        .attach("attachments[]", Upload::from_data("contexto", "mi-informe.txt"))
        .await
        .assert_ok();

    let chat = Chat::find_or_fail(chat.id).await?;
    assert_eq!(chat.title, "mi-informe.txt");

    Ok(())
}

#[laravel::test]
async fn llm_request_includes_extracted_text_from_attachments(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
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
        .form([("content", "mira")])
        .attach("attachments[]", Upload::from_data("detalle adjunto", "extra.txt"))
        .await
        .assert_ok();

    http.assert_sent(|request| {
        let messages = &request.data()["messages"];
        let user = messages
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["role"] == "user"));
        let content = user.and_then(|row| row["content"].as_str());
        content.is_some_and(|value| value.contains("detalle adjunto") && value.contains("mira"))
    });

    Ok(())
}

#[laravel::test]
async fn images_are_sent_when_model_supports_vision(app: Application) -> laravel::Result<()> {
    let owner = User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await?;
    let provider = Provider::factory()
        .for_(Provider::user, &owner)
        .state(|provider, _| {
            provider
                .base_url("https://api.openai.com/v1")
                .models(ProviderModels(vec![ProviderModel {
                    name: "gpt-4o".into(),
                    vision: Some(true),
                }]))
        })
        .create()
        .await?;
    let chat = Chat::factory()
        .for_(Chat::user, &owner)
        .for_(Chat::provider, &provider)
        .state(|chat, _| chat.model("gpt-4o"))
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
        .form([("content", "")])
        .attach("attachments[]", Upload::from_data(PNG, "foto.png"))
        .await
        .assert_ok();

    http.assert_sent(|request| {
        let body = request.data();
        let messages = body["messages"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["role"] == "user"))
            .and_then(|row| row["content"].as_array());
        messages.is_some_and(|parts| parts.iter().any(|part| part["type"] == "image_url"))
    });

    Ok(())
}

#[laravel::test]
async fn images_are_not_sent_without_vision(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;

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
        .form([("content", "mira")])
        .attach("attachments[]", Upload::from_data(PNG, "foto.png"))
        .await
        .assert_ok()
        .assert_see("event: attachments")
        .assert_see("no_vision");

    http.assert_sent(|request| {
        let body = request.data();
        let messages = body["messages"]
            .as_array()
            .and_then(|rows| rows.iter().find(|row| row["role"] == "user"))
            .and_then(|row| row["content"].as_str());
        messages.is_some_and(|content| content.contains("mira") && !content.contains("image_url"))
    });

    let stored = Attachment::query()
        .filter(Attachment::chat_id.eq(chat.id))
        .first_or_fail()
        .await?;
    assert!(!stored.sent_to_model);

    Ok(())
}

#[laravel::test]
async fn only_images_without_vision_are_rejected_like_empty(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;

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
        .form([("content", "")])
        .attach("attachments[]", Upload::from_data(PNG, "foto.png"))
        .await
        .assert_status(422);

    http.assert_nothing_sent();

    app.assert_database_missing("messages", json!({ "chat_id": chat.id, "role": "user" }))
        .await;
    app.assert_database_missing(
        "attachments",
        json!({ "chat_id": chat.id, "original_name": "foto.png" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn eleven_attachments_keep_ten_and_report_limit(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;

    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    let mut request = app
        .post(format!("/chats/{}/messages", chat.id))
        .form([("content", "lote")]);

    for index in 1..=11 {
        request = request.attach(
            "attachments[]",
            Upload::from_data(format!("archivo {index}"), format!("f{index}.txt")),
        );
    }

    request
        .await
        .assert_ok()
        .assert_see("event: attachments")
        .assert_see("file_limit_exceeded");

    let count = Attachment::query()
        .filter(Attachment::chat_id.eq(chat.id))
        .count()
        .await?;
    assert_eq!(count, 10);

    app.assert_database_missing("attachments", json!({ "chat_id": chat.id, "original_name": "f11.txt" }))
        .await;
    app.assert_database_has("attachments", json!({ "chat_id": chat.id, "original_name": "f1.txt" }))
        .await;
    app.assert_database_has("attachments", json!({ "chat_id": chat.id, "original_name": "f10.txt" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn mixed_send_reports_omitted_files_in_sse(app: Application) -> laravel::Result<()> {
    let chat = chat_for_fake_provider().await?;
    let _http = client::fake().with(
        "api.openai.com/*",
        client::response()
            .header("content-type", "text/event-stream")
            .body(concat!(
                "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
                "data: [DONE]\n\n",
            )),
    );

    app.post(format!("/chats/{}/messages", chat.id))
        .form([("content", "hola")])
        .attach("attachments[]", Upload::from_data("bien", "ok.txt"))
        .attach("attachments[]", Upload::from_data(vec![0_u8; 64], "mal.exe"))
        .await
        .assert_ok()
        .assert_see("event: attachments")
        .assert_see("mal.exe")
        .assert_see("type");

    Ok(())
}
