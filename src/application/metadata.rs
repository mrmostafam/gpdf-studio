use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::infrastructure::qpdf::parse;

/// DTO returned after a successful metadata/page-label update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataReport {
    pub output: PathBuf,
}

/// Current `/Info` fields (title/author/…) of `path`, decoded for editing.
pub fn get_metadata(engine: &dyn PdfEngine, path: &Path) -> AppResult<Vec<(String, String)>> {
    let op = Operation::Info { input: path.to_path_buf(), password: None };
    let out = engine.run(&op)?;
    Ok(parse::info_fields_from_json(&out.stdout))
}

/// Apply edited `/Info` fields into a copy of the file. An empty value
/// removes that key.
pub fn update_metadata(
    engine: &dyn PdfEngine,
    input: &Path,
    output: &Path,
    fields: Vec<(String, String)>,
) -> AppResult<MetadataReport> {
    let op = Operation::UpdateInfo {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        fields,
    };
    engine.run(&op)?;
    Ok(MetadataReport { output: output.to_path_buf() })
}

/// Set explicit page labels, e.g. `["1:r", "5:D"]` (first spec must start at
/// page 1, specs in increasing order — enforced by QPDF too).
pub fn set_page_labels(
    engine: &dyn PdfEngine,
    input: &Path,
    output: &Path,
    specs: Vec<String>,
) -> AppResult<MetadataReport> {
    let first_ok = specs
        .first()
        .and_then(|s| s.split(':').next())
        .is_some_and(|p| p.trim() == "1");
    if !first_ok {
        return Err(AppError::Other(
            "the first page-label spec must start at page 1 (e.g. 1:D)".into(),
        ));
    }
    let op = Operation::SetPageLabels {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        specs,
    };
    engine.run(&op)?;
    Ok(MetadataReport { output: output.to_path_buf() })
}
