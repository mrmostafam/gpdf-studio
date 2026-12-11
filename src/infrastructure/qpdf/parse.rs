use crate::application::ProcessOutput;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::infrastructure::logging::redact;

/// Map a finished QPDF run to `Ok(output)` or a typed error.
/// Exit codes (verified against qpdf 12.x): 0 clean, 2 errors, 3 warnings only.
pub fn map_result(op: &Operation, mut out: ProcessOutput) -> AppResult<ProcessOutput> {
    let secret = op.secret();
    out.stderr = redact(&out.stderr, secret);
    out.stdout = redact(&out.stdout, secret);
    match out.exit_code {
        0 | 3 => Ok(out),
        2 => Err(classify(op, &out)),
        code => Err(AppError::QpdfFailed { exit_code: code, details: out.stderr.clone() }),
    }
}

fn classify(op: &Operation, out: &ProcessOutput) -> AppError {
    let s = out.stderr.to_lowercase();
    // qpdf says "invalid password" both when none was given and when the
    // given one is wrong; only the latter is IncorrectPassword.
    if s.contains("invalid password") && op.secret().is_none() {
        AppError::PasswordRequired
    } else if s.contains("invalid password") {
        AppError::IncorrectPassword
    } else if s.contains("password required") || s.contains("requires a password") || s.contains("no password given") {
        AppError::PasswordRequired
    } else {
        AppError::QpdfFailed { exit_code: 2, details: out.stderr.clone() }
    }
}

/// Page count from `--json` (`pages` array length); `None` if unparsable.
pub fn page_count(json: &str) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("pages")?.as_array().map(|a| a.len() as u32)
}

/// `encrypt.encrypted` flag from `--json`.
pub fn encrypted(json: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("encrypt")?.get("encrypted")?.as_bool()
}

/// "PDF Version: 1.7 extension level 8" line from `--check` output.
pub fn pdf_version(check_text: &str) -> Option<String> {
    check_text
        .lines()
        .find_map(|l| l.trim().strip_prefix("PDF Version:"))
        .map(|v| v.trim().to_string())
}

/// Linearized? (--check prints "File is (not) linearized".)
pub fn linearized(check_text: &str) -> Option<bool> {
    if check_text.contains("File is not linearized") {
        Some(false)
    } else if check_text.contains("File is linearized") {
        Some(true)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn op() -> Operation {
        Operation::Info { input: PathBuf::from("in.pdf"), password: None }
    }

    fn out(code: i32, stderr: &str) -> ProcessOutput {
        ProcessOutput { exit_code: code, stdout: String::new(), stderr: stderr.into() }
    }

    #[test]
    fn exit_codes() {
        assert!(map_result(&op(), out(0, "")).is_ok());
        assert!(map_result(&op(), out(3, "WARNING: x")).is_ok()); // warnings = success w/ diagnostics
        assert!(matches!(map_result(&op(), out(2, "boom")), Err(AppError::QpdfFailed { .. })));
    }

    #[test]
    fn password_errors_classified() {
        // No password supplied with the op -> "required", not "incorrect".
        assert!(matches!(map_result(&op(), out(2, "invalid password")), Err(AppError::PasswordRequired)));
        assert!(matches!(map_result(&op(), out(2, "password required")), Err(AppError::PasswordRequired)));
        let dec = Operation::Decrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            password: "wrong".into(),
        };
        assert!(matches!(map_result(&dec, out(2, "invalid password")), Err(AppError::IncorrectPassword)));
    }

    #[test]
    fn parses_info_fields() {
        let json = r#"{"pages":[{},{}],"encrypt":{"encrypted":true}}"#;
        assert_eq!(page_count(json), Some(2));
        assert_eq!(encrypted(json), Some(true));
        let check = "PDF Version: 1.7 extension level 8\nFile is not linearized\n";
        assert_eq!(pdf_version(check).as_deref(), Some("1.7 extension level 8"));
        assert_eq!(linearized(check), Some(false));
        assert_eq!(linearized("File is linearized\n"), Some(true));
    }
}
