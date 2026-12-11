use std::path::PathBuf;

use gpui_kit::ExternalPaths;

/// Filter dropped paths down to PDFs (case-insensitive extension).
pub fn pdf_paths(paths: &ExternalPaths) -> Vec<PathBuf> {
    paths
        .paths()
        .iter()
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .cloned()
        .collect()
}
