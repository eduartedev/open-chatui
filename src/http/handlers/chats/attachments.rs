use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use crate::actions::chat::purge_attachment_storage::delete_attachment_file;
use crate::models::{Attachment, AttachmentKind, AttachmentPolicy, Chat, User};
use crate::support::owner::current_owner;

fn ensure_attachment_belongs_to_chat(chat: &Chat, attachment: &Attachment) -> laravel::Result<()> {
    if attachment.chat_id != chat.id {
        laravel::abort!(404);
    }
    Ok(())
}

pub async fn show(
    auth: Auth<User>,
    chat: Chat,
    attachment: Attachment,
) -> laravel::Result<FileResponse> {
    ensure_attachment_belongs_to_chat(&chat, &attachment)?;

    let owner = current_owner(auth).await?;
    owner.authorize(AttachmentPolicy::view, &attachment).await?;

    let disk = storage::disk("local")?;

    if attachment.kind == AttachmentKind::Image {
        Ok(disk.response(&attachment.storage_path)?)
    } else {
        Ok(disk
            .download(&attachment.storage_path)?
            .name(&attachment.original_name))
    }
}

pub async fn destroy(
    auth: Auth<User>,
    chat: Chat,
    attachment: Attachment,
) -> laravel::Result<Redirect> {
    ensure_attachment_belongs_to_chat(&chat, &attachment)?;

    let owner = current_owner(auth).await?;
    owner.authorize(AttachmentPolicy::delete, &attachment).await?;

    delete_attachment_file(&attachment).await?;
    attachment.delete().await?;

    Ok(redirect!(super::show, &chat))
}