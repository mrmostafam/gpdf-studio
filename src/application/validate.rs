use std::path::Path;

use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::domain::validate::{ValidationReport, ValidationStatus};

/// Run `qpdf --check`. Exit 3 (warnings) is a successful report, exit 2 is an
/// `Errors` report; infrastructure errors (missing/password) propagate.
pub fn validate(engine: &dyn crate::application::PdfEngine, path: &Path) -> AppResult<ValidationReport> {
    let op = Operation::Validate { input: path.to_path_buf(), password: None };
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

fn lines(stdout: &str, stderr: &str) -> Vec<String> {
    format!("{stdout}{stderr}")
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}
