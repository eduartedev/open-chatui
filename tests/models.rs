use app::models::{
    Attachment, AttachmentKind, AttachmentPolicy, Chat, ChatPolicy, ChatSettings, Message, MessagePolicy, MessageRole,
    MessageStatus, Provider, ProviderCapabilities, ProviderDriver, ProviderModel, ProviderModels, ProviderPolicy,
    User,
};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn provider_factory_creates_owned_provider(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let provider = Provider::factory().for_(Provider::user, &user).create().await?;

    assert_eq!(provider.user_id, user.id);
    assert_eq!(provider.driver, ProviderDriver::OpenaiCompatible);
    assert!(provider.enabled);
    assert_eq!(&*provider.api_key, "sk-test-key");
    assert_eq!(
        &*provider.models,
        &[ProviderModel {
            name: "gpt-4o-mini".into(),
            vision: None,
        }][..],
    );
    assert_eq!(provider.capabilities, ProviderCapabilities::default());

    Ok(())
}

#[laravel::test]
async fn provider_api_key_is_omitted_from_serialization(_app: Application) -> laravel::Result<()> {
    let provider = Provider::factory().create().await?;
    let value = serde_json::to_value(&provider)?;

    assert!(value.get("api_key").is_none());
    assert_eq!(value["name"], provider.name);
    assert_eq!(value["driver"], "openai_compatible");

    Ok(())
}

#[laravel::test]
async fn provider_policy_allows_owner_and_hides_others(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let provider = Provider::factory().for_(Provider::user, &owner).create().await?;

    assert!(owner.can(ProviderPolicy::view, &provider).await?);
    assert!(!other.can(ProviderPolicy::view, &provider).await?);
    assert!(owner.can(ProviderPolicy::update, &provider).await?);
    assert!(!other.can(ProviderPolicy::delete, &provider).await?);

    Ok(())
}

#[laravel::test]
async fn chat_factory_recycles_user_onto_provider(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let chat = Chat::factory().recycle(&user).create().await?;

    assert_eq!(chat.user_id, user.id);

    let provider = Provider::find_or_fail(chat.provider_id).await?;
    assert_eq!(provider.user_id, user.id);

    Ok(())
}

#[laravel::test]
async fn chat_policy_allows_owner_and_hides_others(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let chat = Chat::factory().recycle(&owner).create().await?;

    assert!(owner.can(ChatPolicy::view, &chat).await?);
    assert!(!other.can(ChatPolicy::view, &chat).await?);
    assert!(owner.can(ChatPolicy::delete, &chat).await?);
    assert!(!other.can(ChatPolicy::update, &chat).await?);

    Ok(())
}

#[laravel::test]
async fn message_factory_supports_role_states(_app: Application) -> laravel::Result<()> {
    let chat = Chat::factory().create().await?;
    let user_message = Message::factory().for_(Message::chat, &chat).create().await?;
    let assistant = Message::factory()
        .assistant()
        .for_(Message::chat, &chat)
        .create()
        .await?;
    let system = Message::factory().system().for_(Message::chat, &chat).create().await?;
    let tool = Message::factory().tool().for_(Message::chat, &chat).create().await?;

    assert_eq!(user_message.role, MessageRole::User);
    assert_eq!(user_message.status, MessageStatus::Complete);
    assert_eq!(assistant.role, MessageRole::Assistant);
    assert_eq!(system.role, MessageRole::System);
    assert_eq!(tool.role, MessageRole::Tool);

    let streaming = Message::factory()
        .streaming()
        .for_(Message::chat, &chat)
        .create()
        .await?;
    assert_eq!(streaming.status, MessageStatus::Streaming);

    Ok(())
}

#[laravel::test]
async fn chat_settings_default_is_empty(_app: Application) -> laravel::Result<()> {
    let chat = Chat::factory().create().await?;
    assert_eq!(chat.settings, ChatSettings::default());

    Ok(())
}

#[laravel::test]
async fn message_policy_follows_chat_ownership(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let chat = Chat::factory().recycle(&owner).create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;

    assert!(owner.can(MessagePolicy::view, &message).await?);
    assert!(!other.can(MessagePolicy::view, &message).await?);
    assert!(owner.can(MessagePolicy::create, &chat).await?);
    assert!(!other.can(MessagePolicy::create, &chat).await?);

    Ok(())
}

#[laravel::test]
async fn deleting_a_chat_cascades_to_messages(app: Application) -> laravel::Result<()> {
    let chat = Chat::factory().create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;

    chat.delete().await?;

    app.assert_database_missing("messages", json!({ "id": message.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn provider_models_json_round_trips(_app: Application) -> laravel::Result<()> {
    let provider = Provider::factory()
        .state(|provider, _| {
            provider.models(ProviderModels(vec![
                ProviderModel {
                    name: "gpt-4o".into(),
                    vision: None,
                },
                ProviderModel {
                    name: "gpt-4o-mini".into(),
                    vision: None,
                },
            ]))
        })
        .create()
        .await?;

    let reloaded = Provider::find_or_fail(provider.id).await?;
    assert_eq!(reloaded.models, provider.models);

    Ok(())
}

#[laravel::test]
async fn attachment_factory_creates_owned_attachment(_app: Application) -> laravel::Result<()> {
    let chat = Chat::factory().create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;
    let attachment = Attachment::factory()
        .for_(Attachment::message, &message)
        .for_(Attachment::chat, &chat)
        .create()
        .await?;

    assert_eq!(attachment.message_id, message.id);
    assert_eq!(attachment.chat_id, chat.id);
    assert_eq!(attachment.kind, AttachmentKind::Text);
    assert!(!attachment.storage_path.is_empty());
    assert!(!attachment.original_name.is_empty());

    Ok(())
}

#[laravel::test]
async fn attachment_policy_allows_owner_and_hides_others(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let chat = Chat::factory().recycle(&owner).create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;
    let attachment = Attachment::factory()
        .for_(Attachment::message, &message)
        .for_(Attachment::chat, &chat)
        .create()
        .await?;

    assert!(owner.can(AttachmentPolicy::view, &attachment).await?);
    assert!(!other.can(AttachmentPolicy::view, &attachment).await?);
    assert!(owner.can(AttachmentPolicy::delete, &attachment).await?);
    assert!(!other.can(AttachmentPolicy::delete, &attachment).await?);
    assert!(owner.can(AttachmentPolicy::create, &chat).await?);
    assert!(!other.can(AttachmentPolicy::create, &chat).await?);

    Ok(())
}

#[laravel::test]
async fn deleting_a_chat_cascades_to_attachments(app: Application) -> laravel::Result<()> {
    let chat = Chat::factory().create().await?;
    let message = Message::factory().for_(Message::chat, &chat).create().await?;
    let attachment = Attachment::factory()
        .for_(Attachment::message, &message)
        .for_(Attachment::chat, &chat)
        .create()
        .await?;

    chat.delete().await?;

    app.assert_database_missing("attachments", json!({ "id": attachment.id }))
        .await;
    app.assert_database_missing("messages", json!({ "id": message.id }))
        .await;

    Ok(())
}
