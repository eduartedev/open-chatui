use std::str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractError {
    InvalidUtf8,
    NoText,
}

pub fn read_plain_text(bytes: &[u8]) -> Result<String, ExtractError> {
    str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| ExtractError::InvalidUtf8)
}

pub fn extract_pdf_text(bytes: &[u8]) -> Result<String, ExtractError> {
    let text = pdf_extract::extract_text_from_mem(bytes).map_err(|_| ExtractError::NoText)?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ExtractError::NoText);
    }
    Ok(trimmed.to_string())
}
