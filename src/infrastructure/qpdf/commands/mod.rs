pub mod pages;
pub mod transform;

use std::ffi::OsString;
use std::path::PathBuf;

use crate::domain::error::AppResult;
use crate::domain::operation::Operation;

/// Non-operation inputs a builder needs (kept out of the domain `Operation`).
#[derive(Debug, Default)]
pub struct BuildCtx {
    /// Temp file holding the decrypt password (`--password-file=`), if any.
    pub password_file: Option<PathBuf>,
}

/// Central dispatcher: GPUI/application code never sees raw QPDF flags.
pub fn build(op: &Operation, ctx: &BuildCtx) -> AppResult<Vec<OsString>> {
    match op {
        Operation::Info { .. } | Operation::Validate { .. } | Operation::Encrypt { .. }
        | Operation::Decrypt { .. } | Operation::Optimize { .. }
        | Operation::AddAttachment { .. } | Operation::ListAttachments { .. }
        | Operation::ShowAttachment { .. } | Operation::CopyEncryption { .. }
        | Operation::CopyAttachments { .. } | Operation::Inspect { .. } | Operation::Qdf { .. }
        | Operation::UpdateInfo { .. } | Operation::SetPageLabels { .. } => {
            transform::build(op, ctx)
        }
        Operation::Merge { .. } | Operation::Split { .. } | Operation::Organize { .. } | Operation::Extract { .. } | Operation::Overlay { .. }
        | Operation::Rotate { .. } => pages::build(op),
    }
}

pub fn os(s: impl Into<OsString>) -> OsString {
    s.into()
}

pub fn flag(name: &str, value: impl std::fmt::Display) -> OsString {
    OsString::from(format!("{name}={value}"))
}
