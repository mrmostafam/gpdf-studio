use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;
use crate::domain::page_range::PageRange;

/// DTO returned after a successful extract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub output: PathBuf,
    pub pages_kept: Option<u32>,
}

/// Extract `pages` (in order, duplicates allowed) from `input` into `output`.
pub fn extract_pages(
    engine: &dyn PdfEngine,
    input: &Path,
    pages: PageRange,
    output: &Path,
    password: Option<&str>,
) -> AppResult<ExtractReport> {
    let page_count = super::get_info(engine, input).ok().and_then(|i| i.page_count);
    pages.validate(page_count)?;
    let op = Operation::Extract {
        input: input.to_path_buf(),
        pages,
        output: output.to_path_buf(),
        password: crate::application::engine::password_arg(password),
    };
    engine.run(&op)?;
    let pages_kept = super::get_info(engine, output).ok().and_then(|i| i.page_count);
    Ok(ExtractReport { output: output.to_path_buf(), pages_kept })
}
