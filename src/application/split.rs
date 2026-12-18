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

/// File names QPDF will produce for `total_pages` split `per_file` at a time:
/// the template's `%d` (or zero-padded `%0Nd`) is replaced by 1, 2, 3…
pub(crate) fn expected_split_names(template: &str, per_file: u32, total_pages: u32) -> Vec<String> {
    if per_file == 0 || total_pages == 0 {
        return Vec::new();
    }
    let parts = total_pages.div_ceil(per_file);
    (1..=parts).map(|i| split_name(template, i)).collect()
}

/// (prefix, suffix, specifier_len) spans of every `%d` / `%0Nd` in `template`.
fn specifier_spans(template: &str) -> Vec<(usize, usize)> {
    let bytes = template.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let rest = &template[i + 1..];
            let width_len = if rest.starts_with('0') {
                1 + rest[1..].bytes().take_while(|b| b.is_ascii_digit()).count()
            } else {
                0
            };
            if rest[width_len..].starts_with('d') {
                spans.push((i, i + 1 + width_len + 1));
                i += 1 + width_len + 1;
                continue;
            }
        }
        i += 1;
    }
    spans
}

fn template_specifier_count(template: &str) -> usize {
    specifier_spans(template).len()
}

/// Does `name` look like a split output of `template` (prefix + number +
/// suffix)? Used for the unknown-page-count collision fallback.
fn name_matches_template(name: &str, template: &str) -> bool {
    let spans = specifier_spans(template);
    let [(start, end)] = spans.as_slice() else {
        return false;
    };
    let (prefix, suffix) = (&template[..*start], &template[*end..]);
    let Some(middle) = name.strip_prefix(prefix).and_then(|n| n.strip_suffix(suffix)) else {
        return false;
    };
    !middle.is_empty() && middle.bytes().all(|b| b.is_ascii_digit())
}

fn split_name(template: &str, index: u32) -> String {
    if let Some(start) = template.find("%0") {
        let rest = &template[start + 2..];
        let width_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if rest[width_len..].starts_with('d') {
            let width: usize = rest[..width_len].parse().unwrap_or(0);
            return format!("{}{:0width$}{}", &template[..start], index, &rest[width_len + 1..], width = width);
        }
    }
    template.replacen("%d", &index.to_string(), 1)
}

fn snapshot_pdfs(dir: &Path) -> std::collections::HashSet<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
                .collect()
        })
        .unwrap_or_default()
}

/// First expected output that is the input itself or an existing file.
pub(crate) fn first_collision(expected: &[PathBuf], input: &Path) -> Option<PathBuf> {
    expected.iter().find(|p| p.as_path() == input || p.is_file()).cloned()
}

/// First existing file in `dir` whose name matches the split template (or
/// the input itself): the collision guard when the page count is unknown.
pub(crate) fn first_template_collision(dir: &Path, template: &str, input: &Path) -> Option<PathBuf> {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.as_path() == input || (path.is_file() && name_matches_template(&name, template)) {
                return Some(path);
            }
        }
    }
    None
}

/// Split `input` into `output_dir` using `name_template` (must contain `%d`).
pub fn split_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    output_dir: &Path,
    per_file: u32,
    name_template: &str,
    password: Option<&str>,
) -> AppResult<SplitReport> {
    if per_file == 0 {
        return Err(AppError::Other("pages per file must be at least 1".into()));
    }
    match template_specifier_count(name_template) {
        0 => {
            return Err(AppError::Other(
                "file name must contain %d (e.g. page-%d.pdf) so each part gets a unique name".into(),
            ));
        }
        1 => {}
        _ => {
            return Err(AppError::Other(
                "file name must contain exactly one %d (e.g. page-%d.pdf)".into(),
            ));
        }
    }
    let pw = crate::application::engine::password_arg(password);
    // Page count via the password-aware probe so encrypted inputs still get
    // collision prediction (expected output names) instead of the fallback.
    let input_pages = super::get_info_with_password(engine, input, pw.as_deref())
        .ok()
        .and_then(|i| i.page_count);

    // Predict every output name up front (when the page count is known) and
    // refuse to overwrite the input or any existing file. Without a page
    // count, fall back to a before/after directory diff for the report.
    let expected: Option<Vec<PathBuf>> = input_pages.filter(|&n| n > 0).map(|total| {
        expected_split_names(name_template, per_file, total)
            .iter()
            .map(|name| output_dir.join(name))
            .collect()
    });
    if let Some(exp) = &expected {
        if let Some(hit) = first_collision(exp, input) {
            return Err(if hit.as_path() == input {
                AppError::Other(format!("split output would overwrite the input file: {}", hit.display()))
            } else {
                AppError::OutputExists { path: hit }
            });
        }
    } else if let Some(hit) = first_template_collision(output_dir, name_template, input) {
        // Page count unknown (probe failed): refuse to overwrite anything
        // that already matches the naming pattern.
        return Err(if hit.as_path() == input {
            AppError::Other(format!("split output would overwrite the input file: {}", hit.display()))
        } else {
            AppError::OutputExists { path: hit }
        });
    }
    let before: std::collections::HashSet<PathBuf> = if expected.is_none() {
        snapshot_pdfs(output_dir)
    } else {
        std::collections::HashSet::new()
    };

    let op = Operation::Split {
        input: input.to_path_buf(),
        output_dir: output_dir.to_path_buf(),
        per_file,
        name_template: name_template.to_string(),
        password: pw,
    };
    engine.run(&op)?;

    let mut files: Vec<PathBuf> = match &expected {
        Some(exp) => exp.iter().filter(|p| p.is_file()).cloned().collect(),
        None => snapshot_pdfs(output_dir).difference(&before).cloned().collect(),
    };
    files.sort();
    Ok(SplitReport { files, input_pages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expected_names_cover_every_part() {
        assert_eq!(
            expected_split_names("page-%d.pdf", 1, 3),
            vec!["page-1.pdf", "page-2.pdf", "page-3.pdf"]
        );
        assert_eq!(
            expected_split_names("page-%d.pdf", 2, 5),
            vec!["page-1.pdf", "page-2.pdf", "page-3.pdf"],
            "5 pages at 2 per file = 3 parts"
        );
        assert_eq!(expected_split_names("p-%03d.pdf", 1, 2), vec!["p-001.pdf", "p-002.pdf"]);
        assert!(expected_split_names("page-%d.pdf", 1, 0).is_empty());
    }

    #[test]
    fn collision_detects_input_and_existing_files() {
        let dir = std::env::temp_dir().join(format!("gpdf-split-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("page-1.pdf");
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let existing = dir.join("page-2.pdf");
        std::fs::write(&existing, b"%PDF-old").unwrap();

        // The input itself is a would-be output: must be flagged.
        assert_eq!(first_collision(&[input.clone()], &input), Some(input.clone()));
        // A pre-existing unrelated output file must be flagged too.
        assert_eq!(first_collision(&[dir.join("page-9.pdf"), existing.clone()], &input), Some(existing));
        // Fresh names: no collision.
        assert_eq!(first_collision(&[dir.join("new-1.pdf")], &input), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn template_specifier_counting() {
        assert_eq!(template_specifier_count("page-%d.pdf"), 1);
        assert_eq!(template_specifier_count("p-%03d.pdf"), 1);
        assert_eq!(template_specifier_count("%03d-%d.pdf"), 2);
        assert_eq!(template_specifier_count("plain.pdf"), 0);
        assert_eq!(template_specifier_count("100%.pdf"), 0);
    }

    #[test]
    fn template_matching_and_fallback_collision() {
        assert!(name_matches_template("page-12.pdf", "page-%d.pdf"));
        assert!(name_matches_template("p-001.pdf", "p-%03d.pdf"));
        assert!(!name_matches_template("page-x.pdf", "page-%d.pdf"));
        assert!(!name_matches_template("other-1.pdf", "page-%d.pdf"));
        assert!(!name_matches_template("page-.pdf", "page-%d.pdf"));

        // Unknown page count: a pre-existing file matching the template
        // must still be flagged instead of overwritten blindly.
        let dir = std::env::temp_dir().join(format!("gpdf-split-tmpl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let existing = dir.join("page-7.pdf");
        std::fs::write(&existing, b"%PDF-old").unwrap();
        let input = dir.join("book.pdf");
        assert_eq!(first_template_collision(&dir, "page-%d.pdf", &input), Some(existing));
        assert_eq!(first_template_collision(&dir, "part-%d.pdf", &input), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
