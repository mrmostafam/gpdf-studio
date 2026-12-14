use std::path::Path;

use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::domain::validate::{ValidationReport, ValidationStatus};

/// Run `qpdf --check`. Exit 3 (warnings) is a successful report, exit 2 is an
/// `Errors` report; infrastructure errors (missing/password) propagate.
pub fn validate(
    engine: &dyn crate::application::PdfEngine,
    path: &Path,
    password: Option<&str>,
) -> AppResult<ValidationReport> {
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    let op = Operation::Validate { input: path.to_path_buf(), password: pw };
    match engine.run(&op) {
        Ok(out) => {
            let status = if out.exit_code == 0 {
                ValidationStatus::Clean
            } else {
                ValidationStatus::Warnings
            };
            Ok(ValidationReport { status, messages: lines(&out.stdout, &out.stderr) })
        }
        Err(AppError::QpdfFailed { details, .. }) => Ok(ValidationReport {
            status: ValidationStatus::Errors,
            messages: lines("", &details),
        }),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::engine::test_support::FakeEngine;
    use crate::domain::operation::Operation;

    #[test]
    fn password_flows_into_validate_operation() {
        let fake = FakeEngine::default();
        let _ = validate(&fake, Path::new("in.pdf"), Some("pw123")).unwrap();
        let ops = fake.ops.lock().unwrap();
        assert!(matches!(&ops[0], Operation::Validate { password: Some(pw), .. } if pw == "pw123"), "{:?}", ops[0]);

        let fake2 = FakeEngine::default();
        let _ = validate(&fake2, Path::new("in.pdf"), Some("")).unwrap();
        let ops2 = fake2.ops.lock().unwrap();
        assert!(matches!(&ops2[0], Operation::Validate { password: None, .. }), "{:?}", ops2[0]);
    }
}

fn lines(stdout: &str, stderr: &str) -> Vec<String> {
    format!("{stdout}{stderr}")
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}
