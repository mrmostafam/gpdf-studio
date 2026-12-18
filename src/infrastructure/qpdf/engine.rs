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
    // No engine-owned cancel/running state: each run brings its own token
    // (see PdfEngine::run_with), so overlapping operations on this shared
    // engine cancel independently.
}

impl QpdfEngine {
    /// Locate QPDF, verify its version, and prepare to run operations.
    pub fn new(configured: Option<&Path>, runner: Arc<dyn ProcessRunner>) -> AppResult<Self> {
        let exe = locate(configured)?;
        let version = detect_version(&exe, runner.as_ref())?;
        check_supported(version)?;
        Ok(Self { exe, version, runner })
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
            | Operation::ListAttachments { input, .. } | Operation::ShowAttachment { input, .. }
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

    fn run(&self, op: &Operation) -> AppResult<ProcessOutput> {
        // Uncancellable convenience path (internal probes); interactive
        // runs go through run_with with the view's own token.
        self.run_with(op, &AtomicBool::new(false))
    }

    fn run_with(&self, op: &Operation, cancel_token: &AtomicBool) -> AppResult<ProcessOutput> {
        // A token still set from before this run (preset/cancel pressed
        // while idle) aborts immediately and clears itself, so it can
        // never poison more than this one call.
        if cancel_token.swap(false, Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        // NOTE: a mid-run cancel deliberately leaves the token set. The
        // use-cases probe-then-run on one token and swallow probe errors
        // (.ok()), so clearing here would let the real op execute anyway.
        // The next call on this token aborts at the swap above (and clears).
        self.run_inner(op, cancel_token)
    }
}

impl QpdfEngine {
    fn run_inner(&self, op: &Operation, cancel_token: &AtomicBool) -> AppResult<ProcessOutput> {
        Self::validate_paths(op)?;

        // Info update is two-step: export v2 JSON, merge the edited fields
        // into the /Info object, then apply with --update-from-json.
        if let Operation::UpdateInfo { input, output, fields, password } = op {
            // Encrypted inputs: both steps authenticate via the same temp
            // password file (never argv), cleaned up on every path.
            let pw_path = match password.as_deref().filter(|p| !p.is_empty()) {
                Some(pw) => Some(self.write_temp(pw)?),
                None => None,
            };
            let ctx = BuildCtx { password_file: pw_path.clone() };
            let result = (|| {
                let export = Operation::Info { input: input.clone(), password: password.clone() };
                let export_args = build(&export, &ctx)?;
                let exported = self.runner.run_cancellable(&self.exe, &export_args, cancel_token)?;
                let exported = map_result(&export, exported)?;
                let upd = crate::infrastructure::qpdf::parse::build_info_update_json(&exported.stdout, fields)?;
                let tmp = self.write_temp(&upd)?;
                let args = crate::infrastructure::qpdf::commands::transform::update_info_args(
                    input,
                    output,
                    &tmp,
                    pw_path.as_deref(),
                );
                let out = self.runner.run_cancellable(&self.exe, &args, cancel_token);
                let mapped = match out {
                    Ok(out) => map_result(op, out),
                    Err(e) => Err(e),
                };
                Self::cleanup(&tmp);
                mapped
            })();
            if let Some(p) = &pw_path {
                Self::cleanup(p);
            }
            return result;
        }

        // Password-bearing ops (decrypt, info/validate with password):
        // password only in a --password-file temp file, never argv.
        let pw: Option<&str> = match op {
            Operation::Decrypt { password, .. } => Some(password.as_str()),
            Operation::Info { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Validate { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Inspect { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::SetPageLabels { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Merge { password: Some(pw), .. }
            | Operation::Split { password: Some(pw), .. }
            | Operation::Organize { password: Some(pw), .. }
            | Operation::Extract { password: Some(pw), .. }
            | Operation::Rotate { password: Some(pw), .. }
            | Operation::Overlay { password: Some(pw), .. }
            | Operation::AddAttachment { password: Some(pw), .. }
            | Operation::ListAttachments { password: Some(pw), .. }
            | Operation::ShowAttachment { password: Some(pw), .. }
            | Operation::CopyAttachments { password: Some(pw), .. }
            | Operation::Optimize { password: Some(pw), .. } => Some(pw.as_str()),
            Operation::Qdf { password: Some(pw), .. } => Some(pw.as_str()),
            _ => None,
        };
        if let Some(password) = pw {
            let pw_path = self.write_temp(password)?;
            let ctx = BuildCtx { password_file: Some(pw_path.clone()) };
            let result = (|| {
                let args = build(op, &ctx)?;
                let out = self.runner.run_cancellable(&self.exe, &args, cancel_token)?;
                map_result(op, out)
            })();
            Self::cleanup(&pw_path);
            return result;
        }

        let args = build(op, &BuildCtx::default())?;

        // Encrypt (and any future secret-bearing op): whole argv via @argfile
        // so passwords never appear in the process argument list.
        let secrets = op.secrets();
        if !secrets.is_empty() {
            let content = args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("\n");
            let arg_path = self.write_temp(&content)?;
            let result = (|| {
                let argv: Vec<OsString> = vec![OsString::from(format!("@{}", arg_path.display()))];
                let out = self.runner.run_cancellable(&self.exe, &argv, cancel_token)?;
                let mut out = map_result(op, out)?;
                out.stderr = redact(&out.stderr, &secrets);
                Ok(out)
            })();
            Self::cleanup(&arg_path);
            return result;
        }

        let out = self.runner.run_cancellable(&self.exe, &args, cancel_token)?;
        map_result(op, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::operation::Permissions;
    use crate::infrastructure::qpdf::runner::FakeRunner;
    use std::path::PathBuf;

    /// Runner that blocks until released (or its token flips), so tests can
    /// overlap two engine runs and cancel them independently.
    struct GatedRunner {
        started: Arc<std::sync::atomic::AtomicUsize>,
        release: Arc<AtomicBool>,
    }

    impl ProcessRunner for GatedRunner {
        fn run(&self, exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput> {
            self.run_cancellable(exe, args, &AtomicBool::new(false))
        }

        fn run_cancellable(&self, _exe: &Path, _args: &[OsString], cancel: &AtomicBool) -> AppResult<ProcessOutput> {
            self.started.fetch_add(1, Ordering::SeqCst);
            loop {
                if cancel.load(Ordering::SeqCst) {
                    return Err(AppError::Cancelled);
                }
                if self.release.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Ok(ProcessOutput { exit_code: 0, stdout: String::new(), stdout_bytes: Vec::new(), stderr: String::new() })
        }
    }

    fn wait_for_started(started: &std::sync::atomic::AtomicUsize, at_least: usize) {
        for _ in 0..400 {
            if started.load(Ordering::SeqCst) >= at_least {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("runner never reached {at_least} starts (got {})", started.load(Ordering::SeqCst));
    }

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
    fn encrypt_owner_only_password_still_uses_argfile() {
        // Regression: with no user password, the owner password alone must
        // still go through @argfile, never plain argv.
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-owner-in-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let output = dir.join(format!("gpdf-test-owner-out-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&output);

        let fake = Arc::new(FakeRunner::ok(""));
        let engine = QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: fake.clone() as Arc<dyn ProcessRunner>,
        };
        let op = Operation::Encrypt {
            input: input.clone(),
            output: output.clone(),
            user_pw: String::new(),
            owner_pw: "s3cret-owner".into(),
            permissions: Permissions::preset_full(),
        };
        engine.run(&op).unwrap();

        let seen = fake.seen_args.lock().unwrap().clone();
        assert_eq!(seen.len(), 1, "argv must be only the @argfile, got {seen:?}");
        assert!(seen[0].to_string_lossy().starts_with('@'));
        let argfile = fake.seen_argfile.lock().unwrap().clone().unwrap();
        assert!(argfile.contains("--owner-password=s3cret-owner"), "owner password lives in argfile");

        let _ = std::fs::remove_file(&input);
    }

    #[test]
    fn concurrent_runs_with_separate_tokens_cancel_independently() {
        // Each view owns its cancel token (via run_with), so two overlapping
        // runs on the shared engine must not cancel each other.
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-busy-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();

        let started = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let release = Arc::new(AtomicBool::new(false));
        let engine: Arc<dyn PdfEngine> = Arc::new(QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: Arc::new(GatedRunner { started: started.clone(), release: release.clone() }),
        });
        let op = Operation::Info { input: input.clone(), password: None };
        let token1 = Arc::new(AtomicBool::new(false));
        let token2 = Arc::new(AtomicBool::new(false));

        let first = {
            let engine = engine.clone();
            let op = op.clone();
            let token = token1.clone();
            std::thread::spawn(move || engine.run_with(&op, &token))
        };
        wait_for_started(&started, 1);
        let second = {
            let engine = engine.clone();
            let op = op.clone();
            let token = token2.clone();
            std::thread::spawn(move || engine.run_with(&op, &token))
        };
        wait_for_started(&started, 2);

        // Cancelling run 1 must abort only run 1.
        token1.store(true, Ordering::SeqCst);
        assert!(
            matches!(first.join().unwrap(), Err(AppError::Cancelled)),
            "run 1 must be cancelled by its own token"
        );
        release.store(true, Ordering::SeqCst);
        assert!(second.join().unwrap().is_ok(), "run 2 must complete unaffected");

        let _ = std::fs::remove_file(&input);
    }

    #[test]
    fn preset_token_aborts_run_with_and_clears_for_next() {
        use crate::application::PdfEngine as _;
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-cancel-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let engine = QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: Arc::new(FakeRunner::ok("")) as Arc<dyn ProcessRunner>,
        };
        let op = Operation::Info { input: input.clone(), password: None };
        let preset = AtomicBool::new(true);
        assert!(
            matches!(engine.run_with(&op, &preset), Err(AppError::Cancelled)),
            "preset cancel token must abort before the runner is called"
        );
        assert!(!preset.load(Ordering::Relaxed), "token self-clears so it cannot poison the next run");
        assert!(engine.run_with(&op, &preset).is_ok(), "run after a cancelled one must not stay poisoned");
        assert!(engine.run(&op).is_ok(), "plain run() uses a fresh token");
        let _ = std::fs::remove_file(&input);
    }

    #[test]
    fn cancelled_run_keeps_token_set_so_the_followup_call_aborts_too() {
        // Use-cases probe (Info) then run the real op on the same token,
        // swallowing probe errors with .ok(). If cancel lands during the
        // probe, the token must stay set so the real op aborts at entry
        // instead of running to completion.
        let dir = std::env::temp_dir();
        let input = dir.join(format!("gpdf-test-cancel2-{}.pdf", std::process::id()));
        std::fs::write(&input, b"%PDF-fake").unwrap();
        let started = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let release = Arc::new(AtomicBool::new(false));
        let engine: Arc<dyn PdfEngine> = Arc::new(QpdfEngine {
            exe: PathBuf::from("qpdf"),
            version: (12, 4, 1),
            runner: Arc::new(GatedRunner { started: started.clone(), release: release.clone() }),
        });
        let op = Operation::Info { input: input.clone(), password: None };
        let token = Arc::new(AtomicBool::new(false));
        let running = {
            let engine = engine.clone();
            let op = op.clone();
            let token = token.clone();
            std::thread::spawn(move || engine.run_with(&op, &token))
        };
        wait_for_started(&started, 1);
        token.store(true, Ordering::SeqCst);
        assert!(matches!(running.join().unwrap(), Err(AppError::Cancelled)));
        assert!(token.load(Ordering::SeqCst), "mid-run cancel must leave the token set");
        release.store(true, Ordering::SeqCst);
        assert!(
            matches!(engine.run_with(&op, &token), Err(AppError::Cancelled)),
            "the follow-up call on the same token must abort at entry"
        );
        assert!(engine.run_with(&op, &token).is_ok(), "token self-clears on that abort");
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
            password: None,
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
            password: None,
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
        };
        let op = Operation::Info { input: PathBuf::from("definitely-missing-xyz.pdf"), password: None };
        assert!(matches!(engine.run(&op), Err(AppError::InputMissing { .. })));
    }
}
