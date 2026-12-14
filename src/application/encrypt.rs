use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::{Operation, Permissions};

/// DTO returned after a successful encrypt. `warnings` lists weak settings
/// the user should know about (shown in the UI, not fatal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptReport {
    pub output: PathBuf,
    pub warnings: Vec<String>,
}

/// Encrypt `input` (AES-256) into `output` with the given passwords/permissions.
/// `confirm_pw` must repeat `user_pw` exactly (checked here, before any run).
pub fn encrypt_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    output: &Path,
    user_pw: &str,
    confirm_pw: &str,
    owner_pw: &str,
    permissions: Permissions,
) -> AppResult<EncryptReport> {
    if user_pw != confirm_pw {
        return Err(AppError::Other("User passwords do not match. Type the same password twice.".into()));
    }
    if user_pw.is_empty() && owner_pw.is_empty() {
        return Err(AppError::Other("set a user password, an owner password, or both".into()));
    }
    let mut warnings = Vec::new();
    if user_pw.is_empty() {
        warnings.push("No user password: the file opens without asking, restrictions apply only to editors.".into());
    }
    if owner_pw.is_empty() {
        warnings.push("No owner password: anyone can change the restrictions this app sets.".into());
    }
    if !user_pw.is_empty() && user_pw == owner_pw {
        warnings.push("User and owner passwords are the same; use different ones for stronger protection.".into());
    }
    let op = Operation::Encrypt {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        user_pw: user_pw.to_string(),
        owner_pw: owner_pw.to_string(),
        permissions,
    };
    engine.run(&op)?;
    Ok(EncryptReport { output: output.to_path_buf(), warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::engine::test_support::FakeEngine;

    #[test]
    fn mismatched_confirm_is_rejected_before_the_engine_runs() {
        let fake = FakeEngine::default();
        let r = encrypt_pdf(
            &fake,
            Path::new("in.pdf"),
            Path::new("out.pdf"),
            "secret123",
            "secret124",
            "owner456",
            Permissions::preset_full(),
        );
        assert!(r.is_err(), "mismatched confirm must be an error");
        assert!(fake.ops.lock().unwrap().is_empty(), "engine must not run on mismatch");
    }

    #[test]
    fn matching_confirm_proceeds_and_owner_only_warns() {
        let fake = FakeEngine::default();
        let r = encrypt_pdf(
            &fake,
            Path::new("in.pdf"),
            Path::new("out.pdf"),
            "",
            "",
            "owner456",
            Permissions::preset_full(),
        )
        .unwrap();
        assert_eq!(fake.ops.lock().unwrap().len(), 1);
        assert!(r.warnings.iter().any(|w| w.contains("No user password")), "{:?}", r.warnings);
    }
}
