use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;
use crate::domain::page_range::PageRange;

/// DTO returned after a successful rotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotateReport {
    pub output: PathBuf,
    pub degrees: i32,
    pub page_count: Option<u32>,
}

/// Rotate `pages` of `input` by `degrees` (relative, ±90/180/270) into `output`.
pub fn rotate_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    pages: PageRange,
    degrees: i32,
    output: &Path,
    password: Option<&str>,
) -> AppResult<RotateReport> {
    let pw = crate::application::engine::password_arg(password);
    // Password-aware probe: encrypted inputs must still get range-checked.
    let page_count = super::get_info_with_password(engine, input, pw.as_deref()).ok().and_then(|i| i.page_count);
    pages.validate(page_count)?;
    let op = Operation::Rotate {
        input: input.to_path_buf(),
        pages,
        degrees,
        output: output.to_path_buf(),
        password: pw,
    };
    engine.run(&op)?;
    Ok(RotateReport { output: output.to_path_buf(), degrees, page_count })
}
