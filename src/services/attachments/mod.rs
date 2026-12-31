mod classify;
mod extract;

pub use classify::{ClassifiedAttachment, ClassifyError, classify};
pub use extract::{ExtractError, extract_pdf_text, read_plain_text};

pub const MAX_ATTACHMENT_BYTES: u64 = 20 * 1024 * 1024;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AttachmentKind;

    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00,
        0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d,
        0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    fn minimal_bmp() -> Vec<u8> {
        vec![
            b'B', b'M', 0x3e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3e, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00,
            0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff,
            0xff, 0x00,
        ]
    }

    #[test]
    fn classify_accepts_png_and_txt() {
        let png = classify("photo.png", TINY_PNG).expect("png");
        assert_eq!(png.kind, AttachmentKind::Image);

        let txt = classify("notes.txt", b"hola").expect("txt");
        assert_eq!(txt.kind, AttachmentKind::Text);
    }

    #[test]
    fn classify_rejects_exe_and_bmp() {
        assert_eq!(
            classify("virus.exe", b"MZ\x90\x00"),
            Err(ClassifyError::UnsupportedType)
        );
        assert_eq!(classify("old.bmp", &minimal_bmp()), Err(ClassifyError::UnsupportedType));
    }

    #[test]
    fn read_plain_text_returns_full_contents_over_32k() {
        let body = "x".repeat(32_001);
        let read = read_plain_text(body.as_bytes()).expect("read");
        assert_eq!(read.len(), 32_001);
    }

    #[test]
    fn extract_pdf_text_from_fixture_with_text() {
        let bytes = include_bytes!("../../../tests/fixtures/pdf_with_text.pdf");
        let text = extract_pdf_text(bytes).expect("extract");
        assert!(text.contains("Hola PDF"));
    }

    #[test]
    fn extract_pdf_text_empty_fixture_has_no_usable_text() {
        let bytes = include_bytes!("../../../tests/fixtures/pdf_empty.pdf");
        let err = extract_pdf_text(bytes).unwrap_err();
        assert!(matches!(err, ExtractError::NoText));
    }
}
