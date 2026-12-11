use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;

/// DTO returned after a successful decrypt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecryptReport {
    pub output: PathBuf,
}

/// Remove password protection from `input` into a separate `output` file.
/// The password is handed to QPDF via a temp `--password-file` (never argv).
/// Only usable for files whose password the user legitimately knows.
pub fn decrypt_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    password: &str,
    remove_restrictions: bool,
    output: &Path,
) -> AppResult<DecryptReport> {
    if password.is_empty() {
        return Err(AppError::Other("enter the file's password".into()));
    }
    let op = Operation::Decrypt {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        password: password.to_string(),
        remove_restrictions,
    };
    engine.run(&op)?;
    Ok(DecryptReport { output: output.to_path_buf() })
}
