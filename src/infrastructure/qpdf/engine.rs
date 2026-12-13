use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crate::application::{PdfEngine, ProcessOutput};
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::infrastructure::logging::redact;
use crate::infrastructure::qpdf::commands::{build, BuildCtx};
use crate::infrastructure::qpdf::locate::{check_supported, detect_version, locate};
use crate::infrastructure::qpdf::parse::map_result;
use crate::infrastructure::qpdf::runner::ProcessRunner;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Concrete `PdfEngine`: validates paths, builds args, keeps secrets out of
/// argv (encrypt → `@argfile`, decrypt → `--password-file` temp file).
pub struct QpdfEngine {
    exe: PathBuf,
    version: (u32, u32, u32),
    runner: Arc<dyn ProcessRunner>,
    cancel: Arc<AtomicBool>,
}

impl QpdfEngine {
    /// Locate QPDF, verify its version, and prepare to run operations.
    pub fn new(configured: Option<&Path>, runner: Arc<dyn ProcessRunner>) -> AppResult<Self> {
        let exe = locate(configured)?;
        let version = detect_version(&exe, runner.as_ref())?;
        check_supported(version)?;
        Ok(Self {
            exe,
            version,
            runner,
            cancel: Arc::new(AtomicBool::new(false)),
        })
    }

    fn write_temp(&self, content: &str) -> AppResult<PathBuf> {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "gpdf-{}-{now}-{n}.tmp",
            std::process::id()
        ));
        std::fs::write(&path, content)
            .map_err(|e| AppError::Other(format!("cannot create temp file: {e}")))?;
        Ok(path)
    }

    fn cleanup(path: &Path) {
        let _ = std::fs::remove_file(path);
    }

    fn validate_paths(op: &Operation) -> AppResult<()> {
        let inputs: Vec<&Path> = match op {
            Operation::Info { input, .. } | Operation::Validate { input, .. } => vec![input],
            Operation::Merge { inputs, .. } => inputs.iter().map(|p| p.as_path()).collect(),
            Operation::Split { input, .. } | Operation::Organize { input, .. }
            | Operation::Extract { input, .. }
            | Operation::Rotate { input, .. } | Operation::Encrypt { input, .. }
            | Operation::Decrypt { input, .. } | Operation::Optimize { input, .. }
            | Operation::ListAttachments { input } | Operation::ShowAttachment { input, .. }
            | Operation::Inspect { input, .. } | Operation::Qdf { input, .. }
            | Operation::UpdateInfo { input, .. } | Operation::SetPageLabels { input, .. } => vec![input],
            Operation::Overlay { input, overlay_file, .. } => vec![input, overlay_file],
            Operation::AddAttachment { input, attachment, .. } => vec![input, attachment],
            Operation::CopyEncryption { input, source, .. } => vec![input, source],
            Operation::CopyAttachments { input, source, .. } => vec![input, source],
        };
        for input in inputs {
            if !input.is_file() {
                return Err(AppError::InputMissing { path: input.to_path_buf() });
            }
        }
        let output: Option<&Path> = match op {
            Operation::Merge { output, .. } | Operation::Organize { output, .. }
            | Operation::Extract { output, .. }
            | Operation::Rotate { output, .. } | Operation::Encrypt { output, .. }
            | Operation::CopyEncryption { output, .. }
            | Operation::Decrypt { output, .. } | Operation::Optimize { output, .. }
            | Operation::Overlay { output, .. } | Operation::AddAttachment { output, .. }
            | Operation::CopyAttachments { output, .. } | Operation::Qdf { output, .. }
            | Operation::UpdateInfo { output, .. } | Operation::SetPageLabels { output, .. } => Some(output),
            Operation::Split { output_dir, .. } => {
                if !output_dir.is_dir() {
                    return Err(AppError::Other(format!(
                        "output directory does not exist: {}",
                        output_dir.display()
                    )));
                }
                None
            }
            Operation::Info { .. } | Operation::Validate { .. } | Operation::ListAttachments { .. } | Operation::ShowAttachment { .. } | Operation::Inspect { .. } => None,
        };
        if let Some(out) = output {
            if out.exists() {
                return Err(AppError::OutputExists { path: out.to_path_buf() });
            }
            if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
                if !parent.is_dir() {
                    return Err(AppError::Other(format!(
                        "output directory does not exist: {}",
                        parent.display()
                    )));
                }
            }
        }
        Ok(())
    }
}

impl PdfEngine for QpdfEngine {
    fn version(&self) -> (u32, u32, u32) {
        self.version
    }

    fn executable(&self) -> &Path {
        &self.exe
    }

    fn cancel_token(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    fn request_cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn reset_cancel(&self) {
        self.cancel.store(false, Ordering::Relaxed);
    }

    fn run(&self, op: &Operation) -> AppResult<ProcessOutput> {
        // A token still set from before this run (preset/cancel pressed
        // while idle) aborts immediately and clears itself, so it can
        // never poison more than this one call.
        if self.cancel.swap(false, Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let result = self.run_inner(op);
        if matches!(result, Err(AppError::Cancelled)) {
            self.cancel.store(false, Ordering::Relaxed);
        }
        result
    }
}

impl QpdfEngine {
    fn run_inner(&self, op: &Operation) -> AppResult<ProcessOutput> {
        Self::validate_paths(op)?;

        // Info update is two-step: export v2 JSON, merge the edited fields
        // into the /Info object, then apply with --update-from-json.
        if let Operation::UpdateInfo { input, output, fields } = op {
            let export = Operation::Info { input: input.clone(), password: None };
            let export_args = build(&export, &BuildCtx::default())?;
            let exported = self.runner.run_cancellable(&self.exe, &export_args, &self.cancel)?;
            let exported = map_result(&export, exported)?;
            let upd = crate::infrastructure::qpdf::parse::build_info_update_json(&exported.stdout, fields)?;
            let tmp = self.write_temp(&upd)?;
            let result = (|| {
                let args = crate::infrastructure::qpdf::commands::transform::update_info_args(input, output, &tmp);
                let out = self.runner.run_cancellable(&self.exe, &args, &self.cancel)?;
                map_result(op, out)
            })();
            Self::cleanup(&tmp);
            return result;
        }

        // Password-bearing ops (decrypt, info/validate with password):
        // password only in a --password-file temp file, never argv.
        let pw: Option<&str> = match op {
            Operation::Decrypt { password, .. } => Some(password.as_str()),
            Operation::Info { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Validate { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Inspect { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Qdf { password: Some(pw), .. } => Some(pw.as_str()),
            _ => None,
        };
        if let Some(password) = pw {
            let pw_path = self.write_temp(password)?;
            let ctx = BuildCtx { password_file: Some(pw_path.clone()) };
            let result = (|| {
                let args = build(op, &ctx)?;
                let out = self.runner.run_cancellable(&self.exe, &args, &self.cancel)?;
                map_result(op, out)
            })();
            Self::cleanup(&pw_path);
            return result;
        }

        let args = build(op, &BuildCtx::default())?;

        // Encrypt (and any future secret-bearing op): whole argv via @argfile
        // so passwords never appear in the process argument list.
        if op.secret().is_some() {
            let content = args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("\n");
            let arg_path = self.write_temp(&content)?;
            let result = (|| {
                let argv: Vec<OsString> = vec![OsString::from(format!("@{}", arg_path.display()))];
                let out = self.runner.run_cancellable(&self.exe, &argv, &self.cancel)?;
                let mut out = map_result(op, out)?;
                out.stderr = redact(&out.stderr, op.secret());
                Ok(out)
            })();
            Self::cleanup(&arg_path);
            return result;
        }

        let out = self.runner.run_cancellable(&self.exe, &args, &self.cancel)?;
        map_result(op, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::operation::Permissions;
    use crate::infrastructure::qpdf::runner::FakeRunner;
    use std::path::PathBuf;

    #[test]
    fn encrypt_hides_password_in_argfile() {
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-in-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let output = dir.join(format!("gpdf-test-out-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&output);

        let fake = Arc::new(FakeRunner::ok(""));
        let engine = QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: fake.clone() as Arc<dyn ProcessRunner>,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let op = Operation::Encrypt {
            input: input.clone(),
            output: output.clone(),
            user_pw: "s3cret-open".into(),
            owner_pw: "s3cret-owner".into(),
            permissions: Permissions {
                print: crate::domain::operation::PrintLevel::Full,
                extract: true,
                modify: crate::domain::operation::ModifyLevel::All,
                annotate: true,
                form: true,
                accessibility: true,
                assemble: true,
                modify_other: true,
                cleartext_metadata: false,
            },
        };
        engine.run(&op).unwrap();

        let seen = fake.seen_args.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert!(seen[0].to_string_lossy().starts_with('@'), "argv must be only @argfile");
        let argfile = fake.seen_argfile.lock().unwrap().clone().unwrap();
        assert!(argfile.contains("--user-password=s3cret-open"), "password lives in argfile");
        let arg_path = seen[0].to_string_lossy()[1..].to_string();
        assert!(!Path::new(&arg_path).exists(), "temp argfile must be cleaned up");

        let _ = std::fs::remove_file(&input);
    }

    #[test]
    fn cancelled_token_aborts_run_and_clears_for_next() {
        use crate::application::PdfEngine as _;
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-cancel-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let engine = QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: Arc::new(FakeRunner::ok("")) as Arc<dyn ProcessRunner>,
            cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let op = Operation::Info { input: input.clone(), password: None };
        engine.request_cancel();
        assert!(
            matches!(engine.run(&op), Err(AppError::Cancelled)),
            "preset cancel token must abort before the runner is called"
        );
        // Token self-clears: the next run proceeds normally.
        assert!(engine.run(&op).is_ok(), "run after a cancelled one must not stay poisoned");
        let _ = std::fs::remove_file(&input);
    }

    /// Live round-trip against a real QPDF when one is installed (skipped
    /// otherwise): update /Info, read it back, then set page labels.
    #[test]
    fn live_metadata_and_labels_roundtrip() {
        use crate::infrastructure::qpdf::runner::StdRunner;
        let Ok(engine) = QpdfEngine::new(None, Arc::new(StdRunner)) else {
            return;
        };
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("att2.pdf");
        if !src.is_file() {
            return;
        }
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-live-in-{}.pdf", std::process::id()));
        let out1 = dir.join(format!("gpdf-live-md-{}.pdf", std::process::id()));
        let out2 = dir.join(format!("gpdf-live-lb-{}.pdf", std::process::id()));
        for p in [&out1, &out2] {
            let _ = std::fs::remove_file(p);
        }
        std::fs::copy(&src, &input).unwrap();

        let upd = Operation::UpdateInfo {
            input: input.clone(),
            output: out1.clone(),
            fields: vec![
                ("Title".to_string(), "Live Title".to_string()),
                ("Author".to_string(), "Live Author".to_string()),
            ],
        };
        engine.run(&upd).unwrap();
        let back = engine
            .run(&Operation::Info { input: out1.clone(), password: None })
            .unwrap();
        let fields = crate::infrastructure::qpdf::parse::info_fields_from_json(&back.stdout);
        assert!(fields.contains(&("Title".to_string(), "Live Title".to_string())), "{fields:?}");
        assert!(fields.contains(&("Author".to_string(), "Live Author".to_string())), "{fields:?}");

        let labels = Operation::SetPageLabels {
            input: out1.clone(),
            output: out2.clone(),
            specs: vec!["1:r".to_string()],
        };
        engine.run(&labels).unwrap();
        assert!(out2.is_file());

        for p in [&input, &out1, &out2] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn missing_input_is_typed_error() {
        let engine = QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: Arc::new(FakeRunner::ok("")) as Arc<dyn ProcessRunner>,
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let op = Operation::Info { input: PathBuf::from("definitely-missing-xyz.pdf"), password: None };
        assert!(matches!(engine.run(&op), Err(AppError::InputMissing { .. })));
    }
}
