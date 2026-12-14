use crate::domain::error::AppResult;
use crate::domain::operation::Operation;

/// Normalize a user-entered password field: blank means "no password".
pub(crate) fn password_arg(password: Option<&str>) -> Option<String> {
    password.filter(|p| !p.is_empty()).map(str::to_string)
}

/// Result of one QPDF run. Exit 3 (warnings only) is still `Ok` — warnings
/// live in `stderr` for the UI to display. Secrets are already redacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub exit_code: i32,
    pub stdout: String,
    /// Raw stdout bytes (binary-safe; stdout is the lossy view).
    pub stdout_bytes: Vec<u8>,
    pub stderr: String,
}

/// Shared, replaceable engine handle. Settings swaps the inner engine
/// (e.g. after changing the QPDF path) without recreating views.
pub type EngineHandle = std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<dyn PdfEngine>>>>;

pub fn engine_handle(engine: Option<std::sync::Arc<dyn PdfEngine>>) -> EngineHandle {
    std::sync::Arc::new(std::sync::Mutex::new(engine))
}

/// DIP boundary: use cases depend on this trait, never on `std::process`.
pub trait PdfEngine: Send + Sync {
    fn run(&self, op: &Operation) -> AppResult<ProcessOutput>;
    fn version(&self) -> (u32, u32, u32);
    fn executable(&self) -> &std::path::Path;

    /// Run `op` observing the caller's cancellation token: when it flips,
    /// the running operation aborts with `AppError::Cancelled`. Each view
    /// owns one token per run, so overlapping operations on the shared
    /// engine cancel independently. Default: token ignored (unsupported).
    fn run_with(&self, op: &Operation, _cancel: &std::sync::atomic::AtomicBool) -> AppResult<ProcessOutput> {
        self.run(op)
    }
}

/// A `PdfEngine` facade binding a shared engine to one caller's cancel
/// token. Views construct one per run and hand it to the use-case
/// functions, so application signatures stay token-free while cancellation
/// stays per-operation.
pub struct ScopedEngine {
    inner: std::sync::Arc<dyn PdfEngine>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl ScopedEngine {
    pub fn new(inner: std::sync::Arc<dyn PdfEngine>, cancel: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Self {
        Self { inner, cancel }
    }
}

impl PdfEngine for ScopedEngine {
    fn run(&self, op: &Operation) -> AppResult<ProcessOutput> {
        self.inner.run_with(op, &self.cancel)
    }

    fn run_with(&self, op: &Operation, cancel: &std::sync::atomic::AtomicBool) -> AppResult<ProcessOutput> {
        self.inner.run_with(op, cancel)
    }

    fn version(&self) -> (u32, u32, u32) {
        self.inner.version()
    }

    fn executable(&self) -> &std::path::Path {
        self.inner.executable()
    }
}

/// Test double recording every operation handed to the engine.
#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::sync::Mutex;

    pub struct FakeEngine {
        pub ops: Mutex<Vec<Operation>>,
        exe: std::path::PathBuf,
    }

    impl Default for FakeEngine {
        fn default() -> Self {
            Self { ops: Mutex::new(Vec::new()), exe: std::path::PathBuf::from("qpdf") }
        }
    }

    impl PdfEngine for FakeEngine {
        fn run(&self, op: &Operation) -> AppResult<ProcessOutput> {
            self.ops.lock().unwrap().push(op.clone());
            Ok(ProcessOutput {
                exit_code: 0,
                stdout: "{\"pages\":[],\"encrypt\":{\"encrypted\":false}}".into(),
                stdout_bytes: Vec::new(),
                stderr: String::new(),
            })
        }
        fn version(&self) -> (u32, u32, u32) {
            (12, 4, 1)
        }
        fn executable(&self) -> &std::path::Path {
            &self.exe
        }
    }
}
