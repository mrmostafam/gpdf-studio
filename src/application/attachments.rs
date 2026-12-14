use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::infrastructure::qpdf::parse::{self, AttachmentInfo};

pub use parse::AttachmentInfo as AttachmentEntry;

/// DTO returned after adding an attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentReport {
    pub output: PathBuf,
}

/// Embed `attachment` into a copy of `pdf` at `output`.
pub fn add_attachment(
    engine: &dyn PdfEngine,
    pdf: &Path,
    attachment: &Path,
    filename: Option<String>,
    description: Option<String>,
    output: &Path,
    password: Option<&str>,
) -> AppResult<AttachmentReport> {
    let op = Operation::AddAttachment {
        input: pdf.to_path_buf(),
        attachment: attachment.to_path_buf(),
        filename,
        description,
        output: output.to_path_buf(),
        password: crate::application::engine::password_arg(password),
    };
    engine.run(&op)?;
    Ok(AttachmentReport { output: output.to_path_buf() })
}

/// List embedded files in `pdf` (`--verbose --list-attachments`).
pub fn list_attachments(
    engine: &dyn PdfEngine,
    pdf: &Path,
    password: Option<&str>,
) -> AppResult<Vec<AttachmentEntry>> {
    let op = Operation::ListAttachments {
        input: pdf.to_path_buf(),
        password: crate::application::engine::password_arg(password),
    };
    let out = engine.run(&op)?;
    Ok(parse::attachments(&out.stdout))
}

/// Copy all embedded files from `source` into a copy of `pdf` at `output`.
pub fn copy_attachments(
    engine: &dyn PdfEngine,
    pdf: &Path,
    source: &Path,
    prefix: Option<String>,
    output: &Path,
    password: Option<&str>,
) -> AppResult<AttachmentReport> {
    let op = Operation::CopyAttachments {
        input: pdf.to_path_buf(),
        source: source.to_path_buf(),
        prefix,
        output: output.to_path_buf(),
        password: crate::application::engine::password_arg(password),
    };
    engine.run(&op)?;
    Ok(AttachmentReport { output: output.to_path_buf() })
}

/// Write one embedded file's bytes to `dest` (`--show-attachment` to stdout).
pub fn extract_attachment(
    engine: &dyn PdfEngine,
    pdf: &Path,
    key: &str,
    dest: &Path,
    password: Option<&str>,
) -> AppResult<()> {
    let op = Operation::ShowAttachment {
        input: pdf.to_path_buf(),
        key: key.to_string(),
        password: crate::application::engine::password_arg(password),
    };
    let out = engine.run(&op)?;
    std::fs::write(dest, &out.stdout_bytes)
        .map_err(|e| AppError::Other(format!("cannot write {}: {e}", dest.display())))?;
    Ok(())
}
