use std::path::PathBuf;

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;

/// DTO returned to the presentation layer after a successful merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub output: PathBuf,
    pub input_count: usize,
    pub pages: Option<u32>,
}

/// Merge `inputs` (in order) into `output`. Requires at least two inputs.
pub fn merge_pdfs(engine: &dyn PdfEngine, inputs: Vec<PathBuf>, output: PathBuf) -> AppResult<MergeReport> {
    if inputs.len() < 2 {
        return Err(AppError::Other("choose at least two PDF files to merge".into()));
    }
    let input_count = inputs.len();
    let op = Operation::Merge { inputs, output: output.clone() };
    engine.run(&op)?;
    let pages = super::get_info(engine, &output).ok().and_then(|i| i.page_count);
    Ok(MergeReport { output, input_count, pages })
}
