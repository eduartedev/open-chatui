use app::actions::chat::{IncomingAttachment, accept_attachments};
use app::models::{Attachment, Chat, Message, Provider, User};
use app::support::owner::LOCAL_OWNER_EMAIL;
use app::testing;
use laravel::http::client;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

use app::services::attachments::MAX_ATTACHMENT_BYTES;

fn app_with_auth() -> laravel::Application {
    testing::configure().with_env("AUTH_REQUIRED", "true").create()
}

async fn local_owner() -> laravel::Result<User> {
    User::query()
        .filter(User::email.eq(LOCAL_OWNER_EMAIL))
        .first_or_fail()
        .await
}

async fn chat_with_fake_provider(owner: &User) -> laravel::Result<Chat> {
    let provider = Provider::factory()
        .for_(Provider::user, owner)
        .state(|provider, _| provider.base_url("https://api.openai.com/v1"))
        .create()
        .await?;

    Chat::factory()
        .for_(Chat::user, owner)
        .for_(Chat::provider, &provider)
        .create()
        .await
}

async fn seed_txt_attachment(
    chat: &Chat,
    content: &'static str,
    name: &str,
) -> laravel::Result<Attachment> {
    let message = Message::factory()
        .for_(Message::chat, chat)
        .state(|message, _| message.content("hola"))
        .create()
        .await?;

    let result = accept_attachments(
        chat,
        &message,
        vec![IncomingAttachment {
            original_name: name.into(),
            bytes: content.as_bytes().to_vec(),
        }],
    )
    .await?;

    Ok(result.accepted.into_iter().next().expect("attachment"))
}

#[laravel::test]
async fn accept_attachments_persists_valid_txt_and_rejects_oversized(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let chat = Chat::factory().create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;

    let valid = accept_attachments(
        &chat,
        &message,
        vec![IncomingAttachment {
            original_name: "log.txt".into(),
            bytes: b"linea valida".to_vec(),
        }],
    )
    .await?;

    assert_eq!(valid.accepted.len(), 1);
    assert!(valid.omitted.is_empty());
    assert_eq!(valid.accepted[0].original_name, "log.txt");
    assert_eq!(valid.accepted[0].extracted_text.as_deref(), Some("linea valida"));

    let oversized = accept_attachments(
        &chat,
        &message,
        vec![
            IncomingAttachment {
                original_name: "ok.txt".into(),
                bytes: b"ok".to_vec(),
            },
            IncomingAttachment {
                original_name: "huge.bin".into(),
                bytes: vec![0_u8; (MAX_ATTACHMENT_BYTES as usize) + 1],
            },
        ],
    )
    .await?;

    assert_eq!(oversized.accepted.len(), 1);
    assert_eq!(oversized.accepted[0].original_name, "ok.txt");
    assert_eq!(oversized.omitted.len(), 1);
    assert_eq!(oversized.omitted[0].original_name, "huge.bin");
    assert_eq!(oversized.omitted[0].reason, app::actions::chat::OmitReason::Size);

    _app.assert_database_count("attachments", 2).await;

    Ok(())
}

#[laravel::test]
async fn chat_show_lists_attachment_metadata_without_sensitive_fields(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;
    accept_attachments(
        &chat,
        &message,
        vec![IncomingAttachment {
            original_name: "informe.txt".into(),
            bytes: b"contenido privado".to_vec(),
        }],
    )
    .await?;

    app.get(format!("/chats/{}", chat.id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Chats/Show")
        .equals("messages.0.attachments.0.original_name", "informe.txt")
        .equals("messages.0.attachments.0.kind", "text")
        .missing("messages.0.attachments.0.storage_path")
        .missing("messages.0.attachments.0.extracted_text");

    Ok(())
}

#[laravel::test]
async fn owner_can_download_attachment_bytes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "bytes exactos", "datos.txt").await?;

    app.get(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .await
        .assert_ok()
        .assert_download("datos.txt")
        .assert_see("bytes exactos");

    Ok(())
}

#[laravel::test(app = app_with_auth)]
async fn attachment_show_returns_404_for_other_owners_chat(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let other = User::factory().create().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "privado", "privado.txt").await?;

    app.get(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .acting_as(&other)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn attachment_show_returns_404_when_ids_do_not_match(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat_a = chat_with_fake_provider(&owner).await?;
    let chat_b = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat_a, "solo A", "a.txt").await?;

    app.get(format!("/chats/{}/attachments/{}", chat_b.id, attachment.id))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn destroy_attachment_removes_file_and_database_row(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "borrame", "temp.txt").await?;
    let path = attachment.storage_path.clone();

    app.delete(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .await
        .assert_redirect();

    app.assert_database_missing("attachments", json!({ "id": attachment.id }))
        .await;
    disk.assert_missing(&path).await;

    Ok(())
}

#[laravel::test]
async fn destroyed_attachment_content_is_not_sent_to_the_llm(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "texto que debe desaparecer", "viejo.txt").await?;

    app.delete(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .await
        .assert_redirect();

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
        .json(json!({ "content": "siguiente" }))
        .await
        .assert_ok();

    http.assert_sent(|request| {
        let body = request.data().to_string();
        !body.contains("texto que debe desaparecer")
    });

    Ok(())
}

#[laravel::test]
async fn deleting_chat_removes_attachment_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "en chat", "chat.txt").await?;
    let path = attachment.storage_path.clone();

    app.delete(format!("/chats/{}", chat.id))
        .await
        .assert_redirect_to("/chats");

    disk.assert_missing(&path).await;

    app.get(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_auth)]
async fn auth_required_stranger_cannot_show_or_destroy_attachments(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let owner = local_owner().await?;
    let stranger = User::factory().create().await?;
    let chat = chat_with_fake_provider(&owner).await?;
    let attachment = seed_txt_attachment(&chat, "secreto", "secreto.txt").await?;

    app.get(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.delete(format!("/chats/{}/attachments/{}", chat.id, attachment.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_database_has("attachments", json!({ "id": attachment.id }))
        .await;

    Ok(())
}