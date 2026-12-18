use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;
use crate::domain::page_range::PageRange;

/// DTO returned after a successful organize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizeReport {
    pub output: PathBuf,
    pub pages_kept: Option<u32>,
}

/// Build a new PDF from `input` containing `pages` in the given order
/// (duplicates allowed). To delete pages, list the ones to keep.
pub fn organize_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    pages: PageRange,
    output: &Path,
    password: Option<&str>,
) -> AppResult<OrganizeReport> {
    let pw = crate::application::engine::password_arg(password);
    // Password-aware probe: encrypted inputs must still get range-checked.
    let page_count = super::get_info_with_password(engine, input, pw.as_deref()).ok().and_then(|i| i.page_count);
    pages.validate(page_count)?;
    let op = Operation::Organize {
        input: input.to_path_buf(),
        pages,
        output: output.to_path_buf(),
        password: pw,
    };
    engine.run(&op)?;
    let pages_kept = super::get_info(engine, output).ok().and_then(|i| i.page_count);
    Ok(OrganizeReport { output: output.to_path_buf(), pages_kept })
}
