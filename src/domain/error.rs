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
    #[error("Invalid PDF file: {}", path.display())]
    InvalidPdf { path: PathBuf, details: String },
    #[error("This PDF needs a password to open")]
    PasswordRequired,
    #[error("Incorrect password")]
    IncorrectPassword,
    #[error("Invalid page range: {0}")]
    InvalidPageRange(String),
    #[error("Output file already exists: {}", path.display())]
    OutputExists { path: PathBuf },
    #[error("Permission denied: {}", path.display())]
    PermissionDenied { path: PathBuf },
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
            Self::PasswordRequired => "This PDF is password-protected. Enter its password to continue.".into(),
            Self::IncorrectPassword => "The password you entered is incorrect. Please try again.".into(),
            Self::Cancelled => "Operation cancelled.".into(),
            _ => self.to_string(),
        }
    }

    /// Technical detail for the expandable diagnostics section, if any.
    pub fn details(&self) -> Option<&str> {
        match self {
            Self::InvalidPdf { details, .. } | Self::QpdfFailed { details, .. } => Some(details),
            _ => None,
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
