use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;

/// DTO returned after a successful split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitReport {
    pub files: Vec<PathBuf>,
    pub input_pages: Option<u32>,
}

/// Split `input` into `output_dir` using `name_template` (must contain `%d`).
pub fn split_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    output_dir: &Path,
    per_file: u32,
    name_template: &str,
) -> AppResult<SplitReport> {
    if per_file == 0 {
        return Err(AppError::Other("pages per file must be at least 1".into()));
    }
    if !name_template.contains("%d") && !name_template.contains("%0") {
        return Err(AppError::Other(
            "file name must contain %d (e.g. page-%d.pdf) so each part gets a unique name".into(),
        ));
    }
    let input_pages = super::get_info(engine, input).ok().and_then(|i| i.page_count);
    let op = Operation::Split {
        input: input.to_path_buf(),
        output_dir: output_dir.to_path_buf(),
        per_file,
        name_template: name_template.to_string(),
    };
    engine.run(&op)?;
    let prefix = name_template.split('%').next().unwrap_or(name_template);
    let mut files: Vec<PathBuf> = std::fs::read_dir(output_dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf"))
                        && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    Ok(SplitReport { files, input_pages })
}
