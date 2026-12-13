use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::application::ProcessOutput;
use crate::domain::error::{AppError, AppResult};

/// Runs one external process. Mockable for deterministic tests (DIP).
pub trait ProcessRunner: Send + Sync {
    fn run(&self, exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput>;

    /// Like `run`, but polls `cancel` and kills the child when it flips.
    /// Default: honor a pre-set token, otherwise delegate to `run`.
    fn run_cancellable(
        &self,
        exe: &Path,
        args: &[OsString],
        cancel: &AtomicBool,
    ) -> AppResult<ProcessOutput> {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        self.run(exe, args)
    }
}

/// `std::process` implementation. Never a shell; argv passed element-wise.
pub struct StdRunner;

impl ProcessRunner for StdRunner {
    fn run(&self, exe: &Path, args: &[OsString]) -> AppResult<ProcessOutput> {
        self.run_cancellable(exe, args, &AtomicBool::new(false))
    }

    fn run_cancellable(
        &self,
        exe: &Path,
        args: &[OsString],
        cancel: &AtomicBool,
    ) -> AppResult<ProcessOutput> {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // CREATE_NO_WINDOW: qpdf.exe is a console app, and a GUI parent would
        // otherwise flash a console window over the UI on every spawn.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| AppError::Other(format!("failed to start {}: {e}", exe.display())))?;
        // Drain both pipes on threads so a chatty child cannot deadlock.
        let mut out_pipe = child.stdout.take();
        let out_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(p) = out_pipe.as_mut() {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        });
        let mut err_pipe = child.stderr.take();
        let err_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(p) = err_pipe.as_mut() {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        });
        let status = loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Err(AppError::Cancelled);
            }
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => {
                    let _ = out_thread.join();
                    let _ = err_thread.join();
                    return Err(AppError::Other(format!(
                        "waiting for {} failed: {e}",
                        exe.display()
                    )));
                }
            }
        };
        let stdout = out_thread.join().unwrap_or_default();
        let stderr = err_thread.join().unwrap_or_default();
        Ok(ProcessOutput {
            exit_code: status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&stdout).into_owned(),
            stdout_bytes: stdout,
            stderr: String::from_utf8_lossy(&stderr).into_owned(),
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
