use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::{Operation, Permissions};

/// DTO returned after a successful encrypt. `warnings` lists weak settings
/// the user should know about (shown in the UI, not fatal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptReport {
    pub output: PathBuf,
    pub warnings: Vec<String>,
}

/// Encrypt `input` (AES-256) into `output` with the given passwords/permissions.
pub fn encrypt_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    output: &Path,
    user_pw: &str,
    owner_pw: &str,
    permissions: Permissions,
) -> AppResult<EncryptReport> {
    if user_pw.is_empty() && owner_pw.is_empty() {
        return Err(AppError::Other("set a user password, an owner password, or both".into()));
    }
    let mut warnings = Vec::new();
    if user_pw.is_empty() {
        warnings.push("No user password: the file opens without asking, restrictions apply only to editors.".into());
    }
    if owner_pw.is_empty() {
        warnings.push("No owner password: anyone can change the restrictions this app sets.".into());
    }
    if !user_pw.is_empty() && user_pw == owner_pw {
        warnings.push("User and owner passwords are the same; use different ones for stronger protection.".into());
    }
    let op = Operation::Encrypt {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        user_pw: user_pw.to_string(),
        owner_pw: owner_pw.to_string(),
        permissions,
    };
    engine.run(&op)?;
    Ok(EncryptReport { output: output.to_path_buf(), warnings })
}
