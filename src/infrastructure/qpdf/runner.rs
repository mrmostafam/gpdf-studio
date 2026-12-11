use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::application::ProcessOutput;
use crate::domain::error::{AppError, AppResult};

/// Runs one external process. Mockable for deterministic tests (DIP).
pub trait ProcessRunner: Send + Sync {
    fn run(&self, exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput>;
}

/// `std::process` implementation. Never a shell; argv passed element-wise.
/// Note: cancellation is not supported by this runner yet (Phase 4+).
pub struct StdRunner;

impl ProcessRunner for StdRunner {
    fn run(&self, exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput> {
        let output = Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| AppError::Other(format!("failed to start {}: {e}", exe.display())))?;
        Ok(ProcessOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stdout_bytes: output.stdout.clone(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

#[cfg(test)]
pub struct FakeRunner {
    pub output: ProcessOutput,
    /// Args seen by the last run (assert secrets never appear here unprotected).
    pub seen_args: std::sync::Mutex<Vec<OsString>>,
    /// Contents of any `@argfile` passed, read during the run.
    pub seen_argfile: std::sync::Mutex<Option<String>>,
}

#[cfg(test)]
impl FakeRunner {
    pub fn ok(stdout: &str) -> Self {
        Self {
            output: ProcessOutput { exit_code: 0, stdout: stdout.into(), stdout_bytes: stdout.as_bytes().to_vec(), stderr: String::new() },
            seen_args: Default::default(),
            seen_argfile: Default::default(),
        }
    }
}

#[cfg(test)]
impl ProcessRunner for FakeRunner {
    fn run(&self, _exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput> {
        *self.seen_args.lock().unwrap() = args.to_vec();
        if let Some(arg) = args.first().and_then(|a| a.to_str()).filter(|a| a.starts_with('@')) {
            let content = std::fs::read_to_string(&arg[1..]).unwrap_or_default();
            *self.seen_argfile.lock().unwrap() = Some(content);
        }
        Ok(self.output.clone())
    }
}
