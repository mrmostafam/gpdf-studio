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

fn pw(password: Option<&str>) -> Option<String> {
    password.filter(|p| !p.is_empty()).map(str::to_string)
}

/// Current `/Info` fields (title/author/…) of `path`, decoded for editing.
pub fn get_metadata(engine: &dyn PdfEngine, path: &Path, password: Option<&str>) -> AppResult<Vec<(String, String)>> {
    let op = Operation::Info { input: path.to_path_buf(), password: pw(password) };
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
    password: Option<&str>,
) -> AppResult<MetadataReport> {
    let op = Operation::UpdateInfo {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        fields,
        password: pw(password),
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
    password: Option<&str>,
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
        password: pw(password),
    };
    engine.run(&op)?;
    Ok(MetadataReport { output: output.to_path_buf() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::engine::test_support::FakeEngine;

    #[test]
    fn password_flows_into_every_metadata_operation() {
        let fake = FakeEngine::default();
        let _ = get_metadata(&fake, Path::new("in.pdf"), Some("pw123")).unwrap();
        let _ = update_metadata(&fake, Path::new("in.pdf"), Path::new("out.pdf"), vec![], Some("pw123")).unwrap();
        let _ = set_page_labels(&fake, Path::new("in.pdf"), Path::new("out.pdf"), vec!["1:r".into()], Some("pw123")).unwrap();

        let ops = fake.ops.lock().unwrap();
        assert!(matches!(&ops[0], Operation::Info { password: Some(pw), .. } if pw == "pw123"), "{:?}", ops[0]);
        assert!(matches!(&ops[1], Operation::UpdateInfo { password: Some(pw), .. } if pw == "pw123"), "{:?}", ops[1]);
        assert!(matches!(&ops[2], Operation::SetPageLabels { password: Some(pw), .. } if pw == "pw123"), "{:?}", ops[2]);
    }

    #[test]
    fn empty_password_becomes_none() {
        let fake = FakeEngine::default();
        let _ = get_metadata(&fake, Path::new("in.pdf"), Some("")).unwrap();
        let ops = fake.ops.lock().unwrap();
        assert!(matches!(&ops[0], Operation::Info { password: None, .. }), "{:?}", ops[0]);
    }

    #[test]
    fn labels_must_start_at_page_one_before_engine_runs() {
        let fake = FakeEngine::default();
        let r = set_page_labels(&fake, Path::new("in.pdf"), Path::new("out.pdf"), vec!["5:D".into()], None);
        assert!(r.is_err());
        assert!(fake.ops.lock().unwrap().is_empty());
    }
}
