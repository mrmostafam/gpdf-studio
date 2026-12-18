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

/// Cap on captured QPDF stderr (stdout stays uncapped: attachment bytes).
const MAX_STDERR_BYTES: usize = 4 * 1024 * 1024;

/// Drain `r` to EOF, keeping at most `cap` bytes; second value reports
/// whether anything was dropped.
fn read_capped<R: Read>(r: &mut R, cap: usize) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut dropped = false;
    let mut buf = [0u8; 8192];
    loop {
        match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let room = cap.saturating_sub(kept.len());
                let take = room.min(n);
                kept.extend_from_slice(&buf[..take]);
                if take < n {
                    dropped = true;
                }
            }
            Err(_) => break,
        }
    }
    (kept, dropped)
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
            // Diagnostics only: keep the first MAX_STDERR_BYTES, but keep
            // draining so a chatty child never blocks on a full pipe. The
            // tail (usually the fatal line) is cut — shortcut: raise the cap
            // or keep head+tail if a real file ever hides its error past it.
            let mut buf = Vec::new();
            let mut dropped = false;
            if let Some(p) = err_pipe.as_mut() {
                (buf, dropped) = read_capped(p, MAX_STDERR_BYTES);
            }
            if dropped {
                buf.extend_from_slice(b"\n... (stderr truncated)");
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

#[cfg(test)]
mod tests {
    use super::read_capped;
    use std::io::Cursor;

    #[test]
    fn read_capped_keeps_head_and_reports_drops() {
        let (kept, dropped) = read_capped(&mut Cursor::new(b"hello world".to_vec()), 5);
        assert_eq!(kept, b"hello");
        assert!(dropped);
        let (kept, dropped) = read_capped(&mut Cursor::new(b"exact".to_vec()), 5);
        assert_eq!(kept, b"exact");
        assert!(!dropped);
        let (kept, dropped) = read_capped(&mut Cursor::new(Vec::new()), 5);
        assert!(kept.is_empty() && !dropped);
    }
}
