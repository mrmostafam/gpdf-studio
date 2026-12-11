use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;

/// DTO returned after copying encryption settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyEncryptionReport {
    pub output: PathBuf,
}

/// Apply the encryption settings (passwords + restrictions) of `source`
/// to `input`, writing `output`.
pub fn copy_encryption(
    engine: &dyn PdfEngine,
    input: &Path,
    source: &Path,
    source_password: Option<String>,
    output: &Path,
) -> AppResult<CopyEncryptionReport> {
    let op = Operation::CopyEncryption {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        source: source.to_path_buf(),
        source_password,
    };
    engine.run(&op)?;
    Ok(CopyEncryptionReport { output: output.to_path_buf() })
}
