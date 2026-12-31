use app::actions::chat::{IncomingAttachment, OmitReason, accept_attachments};
use app::models::{Chat, Message};
use app::services::attachments::MAX_ATTACHMENT_BYTES;
use laravel::storage;
use laravel::testing::prelude::*;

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
    assert_eq!(oversized.omitted[0].reason, OmitReason::Size);

    _app.assert_database_count("attachments", 2).await;

    Ok(())
}