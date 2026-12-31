use laravel::model::create;
use laravel::storage;
use laravel::str;

use crate::models::{Attachment, AttachmentKind, Chat, Message};
use crate::services::attachments::{ExtractError, MAX_ATTACHMENT_BYTES, classify, extract_pdf_text, read_plain_text};

#[derive(Debug, Clone)]
pub struct IncomingAttachment {
    pub original_name: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmitReason {
    Size,
    Type,
    PdfNoText,
    NoVision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmittedAttachment {
    pub original_name: String,
    pub reason: OmitReason,
}

#[derive(Debug, Clone)]
pub struct AcceptAttachmentsResult {
    pub accepted: Vec<Attachment>,
    pub omitted: Vec<OmittedAttachment>,
}

pub async fn accept_attachments(
    chat: &Chat,
    message: &Message,
    files: Vec<IncomingAttachment>,
) -> laravel::Result<AcceptAttachmentsResult> {
    let disk = storage::disk("local")?;
    let mut accepted = Vec::new();
    let mut omitted = Vec::new();

    for file in files {
        let original_name = file.original_name;

        if file.bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
            omitted.push(OmittedAttachment {
                original_name,
                reason: OmitReason::Size,
            });
            continue;
        }

        let Ok(classified) = classify(&original_name, &file.bytes) else {
            omitted.push(OmittedAttachment {
                original_name,
                reason: OmitReason::Type,
            });
            continue;
        };

        let (extracted_text, sent_to_model) = match classified.kind {
            AttachmentKind::Text => match read_plain_text(&file.bytes) {
                Ok(text) => (Some(text), true),
                Err(ExtractError::InvalidUtf8) => {
                    omitted.push(OmittedAttachment {
                        original_name,
                        reason: OmitReason::Type,
                    });
                    continue;
                }
                Err(ExtractError::NoText) => {
                    omitted.push(OmittedAttachment {
                        original_name,
                        reason: OmitReason::Type,
                    });
                    continue;
                }
            },
            AttachmentKind::Pdf => match extract_pdf_text(&file.bytes) {
                Ok(text) => (Some(text), true),
                Err(ExtractError::NoText) => {
                    omitted.push(OmittedAttachment {
                        original_name,
                        reason: OmitReason::PdfNoText,
                    });
                    continue;
                }
                Err(ExtractError::InvalidUtf8) => {
                    omitted.push(OmittedAttachment {
                        original_name,
                        reason: OmitReason::PdfNoText,
                    });
                    continue;
                }
            },
            AttachmentKind::Image => (None, true),
        };

        let storage_path = storage_path_for(&classified.kind, &classified.mime);
        disk.put(&storage_path, &file.bytes).await?;

        let attachment = create!(Attachment {
            message,
            chat,
            original_name: original_name.clone(),
            storage_path,
            kind: classified.kind,
            mime: classified.mime,
            byte_size: file.bytes.len() as u64,
            extracted_text,
            sent_to_model,
        })
        .await?;

        accepted.push(attachment);
    }

    Ok(AcceptAttachmentsResult { accepted, omitted })
}

fn storage_path_for(kind: &AttachmentKind, mime: &str) -> String {
    let extension = match kind {
        AttachmentKind::Image => image_extension(mime),
        AttachmentKind::Text => "txt",
        AttachmentKind::Pdf => "pdf",
    };

    format!("attachments/{}.{}", str::uuid(), extension)
}

fn image_extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    }
}
