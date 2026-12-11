/// Document information shown by the Info tool. `None` = could not be
/// determined (e.g. encrypted file opened without a password).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfInfo {
    pub page_count: Option<u32>,
    pub pdf_version: Option<String>,
    pub encrypted: bool,
    pub linearized: Option<bool>,
    pub file_size: Option<u64>,
    /// Human-readable permission summary when encrypted (from --json capabilities).
    pub capabilities: Option<String>,
}
