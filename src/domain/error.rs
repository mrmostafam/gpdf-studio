use std::path::PathBuf;

/// Application error. `user_message` is shown in the UI; `details` holds the
/// raw diagnostic (stderr/file path) behind the expandable details section.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("QPDF was not found on this computer")]
    QpdfNotFound,
    #[error("Unsupported QPDF version {found} (need >= {min})")]
    QpdfVersionUnsupported { found: String, min: String },
    #[error("Input file does not exist: {}", path.display())]
    InputMissing { path: PathBuf },
    #[error("This PDF needs a password to open")]
    PasswordRequired,
    #[error("Incorrect password")]
    IncorrectPassword,
    #[error("Invalid page range: {0}")]
    InvalidPageRange(String),
    #[error("Output file already exists: {}", path.display())]
    OutputExists { path: PathBuf },
    #[error("The operation was cancelled")]
    Cancelled,
    /// Generic process failure; `details` carries captured stderr (redacted).
    #[error("QPDF failed (exit {exit_code})")]
    QpdfFailed { exit_code: i32, details: String },
    #[error("Unexpected error: {0}")]
    Other(String),
}

impl AppError {
    /// Short user-facing message (the `Display` text without file details).
    pub fn user_message(&self) -> String {
        match self {
            Self::QpdfNotFound => "QPDF is not installed. Please install it or set its path in Settings.".into(),
            Self::QpdfVersionUnsupported { found, min } => {
                format!("Your QPDF version ({found}) is too old. Version {min} or newer is required.")
            }
            Self::InputMissing { path } => {
                format!("Could not find the input file: {}. It may have been moved or deleted — please choose it again.", path.display())
            }
            Self::PasswordRequired => "This PDF is password-protected. Enter its password to continue.".into(),
            Self::IncorrectPassword => "The password you entered is incorrect. Please try again.".into(),
            Self::InvalidPageRange(detail) => {
                format!("Invalid page range: {detail}. Use numbers and ranges like 1-3,5, or z for the last page.")
            }
            Self::OutputExists { path } => {
                format!("An output file already exists there: {}. Choose a different name or folder — GPDF never overwrites your files.", path.display())
            }
            Self::Cancelled => "Operation cancelled.".into(),
            // Exit codes are internal: the raw QPDF message stays behind
            // “Show details” (`details()`), the primary text says what to do.
            Self::QpdfFailed { .. } => {
                "This operation could not be completed. Check the input file and output location, then try again — see “Show details” for QPDF's message.".into()
            }
            // `Other` payloads already carry the useful sentence; surface it
            // (capitalized) instead of a generic “Unexpected error:” prefix.
            Self::Other(msg) => {
                let mut msg = msg.clone();
                if let Some(c) = msg.get_mut(0..1) {
                    c.make_ascii_uppercase();
                }
                if msg.ends_with('.') || msg.is_empty() { msg } else { format!("{msg}.") }
            }
        }
    }

    /// Technical detail for the expandable diagnostics section, if any.
    pub fn details(&self) -> Option<&str> {
        match self {
            Self::QpdfFailed { details, .. } => Some(details),
            _ => None,
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_messages_hide_internal_codes_but_keep_the_detail() {
        let e = AppError::QpdfFailed { exit_code: 2, details: "boom".into() };
        let msg = e.user_message();
        assert!(!msg.contains("exit"), "no exit code as primary message: {msg}");
        assert!(msg.contains("try again"), "names a recovery: {msg}");
        assert_eq!(e.details(), Some("boom")); // stderr stays behind “Show details”

        let other = AppError::Other("cannot save x.pdf: denied".into()).user_message();
        assert_eq!(other, "Cannot save x.pdf: denied.");
    }
}
