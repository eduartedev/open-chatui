use crate::models::AttachmentKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedAttachment {
    pub kind: AttachmentKind,
    pub mime: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassifyError {
    UnsupportedType,
}

pub fn classify(original_name: &str, bytes: &[u8]) -> Result<ClassifiedAttachment, ClassifyError> {
    if is_pdf(bytes) {
        return Ok(ClassifiedAttachment {
            kind: AttachmentKind::Pdf,
            mime: "application/pdf".into(),
        });
    }

    if let Some(mime) = image_mime(bytes) {
        return Ok(ClassifiedAttachment {
            kind: AttachmentKind::Image,
            mime,
        });
    }

    if plain_text_extension(original_name) {
        return Ok(ClassifiedAttachment {
            kind: AttachmentKind::Text,
            mime: "text/plain".into(),
        });
    }

    Err(ClassifyError::UnsupportedType)
}

fn plain_text_extension(original_name: &str) -> bool {
    let extension = original_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    matches!(
        extension.as_str(),
        "txt"
            | "md"
            | "markdown"
            | "csv"
            | "json"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "go"
            | "java"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "cs"
            | "php"
            | "rb"
            | "swift"
            | "kt"
            | "sql"
            | "sh"
            | "bash"
            | "zsh"
            | "ps1"
            | "yaml"
            | "yml"
            | "toml"
            | "xml"
            | "html"
            | "css"
            | "scss"
            | "svelte"
            | "vue"
    )
}

fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}

fn image_mime(bytes: &[u8]) -> Option<String> {
    if is_bmp(bytes) {
        return None;
    }
    if is_png(bytes) {
        return Some("image/png".into());
    }
    if is_jpeg(bytes) {
        return Some("image/jpeg".into());
    }
    if is_gif(bytes) {
        return Some("image/gif".into());
    }
    if is_webp(bytes) {
        return Some("image/webp".into());
    }
    None
}

fn is_bmp(bytes: &[u8]) -> bool {
    bytes.len() >= 2 && bytes[0] == b'B' && bytes[1] == b'M'
}

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF
}

fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"
}