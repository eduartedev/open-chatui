use laravel::storage;

use crate::models::{Attachment, Chat};

pub async fn delete_attachment_file(attachment: &Attachment) -> laravel::Result<()> {
    let disk = storage::disk("local")?;
    if disk.exists(&attachment.storage_path).await? {
        disk.delete(&attachment.storage_path).await?;
    }
    Ok(())
}

pub async fn delete_chat_attachment_files(chat: &Chat) -> laravel::Result<()> {
    let attachments = Attachment::query()
        .filter(Attachment::chat_id.eq(chat.id))
        .get()
        .await?;

    for attachment in attachments {
        delete_attachment_file(&attachment).await?;
    }

    Ok(())
}
