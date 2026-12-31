use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::storage;

use crate::models::{Attachment, AttachmentKind, Message};
use crate::services::llm::{ChatCompletionContent, ChatCompletionPart, ImageUrlDetail};

pub async fn build_user_content(
    message: &Message,
    attachments: &[Attachment],
    vision_supported: bool,
) -> laravel::Result<ChatCompletionContent> {
    let mut text_parts = Vec::new();

    if !message.content.is_empty() {
        text_parts.push(message.content.clone());
    }

    let disk = storage::disk("local")?;
    let mut image_parts = Vec::new();

    for attachment in attachments {
        if !attachment.sent_to_model {
            continue;
        }

        match attachment.kind {
            AttachmentKind::Text | AttachmentKind::Pdf => {
                if let Some(extracted) = &attachment.extracted_text {
                    if !extracted.is_empty() {
                        text_parts.push(format!("--- {}\n{}", attachment.original_name, extracted));
                    }
                }
            }
            AttachmentKind::Image if vision_supported => {
                let bytes = disk.get(&attachment.storage_path).await?;
                let encoded = STANDARD.encode(bytes);
                let url = format!("data:{};base64,{}", attachment.mime, encoded);
                image_parts.push(ChatCompletionPart::ImageUrl {
                    image_url: ImageUrlDetail { url },
                });
            }
            AttachmentKind::Image => {}
        }
    }

    let combined_text = text_parts.join("\n\n");

    if image_parts.is_empty() {
        return Ok(ChatCompletionContent::Text(combined_text));
    }

    let mut parts = Vec::new();
    if !combined_text.is_empty() {
        parts.push(ChatCompletionPart::Text { text: combined_text });
    }
    parts.extend(image_parts);

    Ok(ChatCompletionContent::Parts(parts))
}
