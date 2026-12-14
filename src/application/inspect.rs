use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::{InspectKind, Operation};

/// Run a deep-inspection query and return its stdout (stderr warnings appended).
pub fn run_inspect(
    engine: &dyn PdfEngine,
    input: &Path,
    kind: InspectKind,
    password: Option<&str>,
) -> AppResult<String> {
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    let op = Operation::Inspect { input: input.to_path_buf(), password: pw, kind };
    let out = engine.run(&op)?;
    Ok(if out.stderr.is_empty() {
        out.stdout
    } else {
        format!("{}\n{}", out.stdout, out.stderr)
    })
}

/// DTO returned after a QDF export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QdfReport {
    pub output: PathBuf,
    /// First chunk of the QDF file as text (lossy; QDF may contain binary bytes).
    pub preview: String,
}

/// Export `input` in QDF mode (`--qdf`) to a text-editable PDF file.
pub fn qdf_export(
    engine: &dyn PdfEngine,
    input: &Path,
    password: Option<&str>,
    output: &Path,
) -> AppResult<QdfReport> {
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    let op = Operation::Qdf { input: input.to_path_buf(), password: pw, output: output.to_path_buf() };
    engine.run(&op)?;
    // Preview only the first chunk: QDF files of large PDFs can be huge,
    // and reading the whole file just to show 12k characters wastes memory.
    let preview = std::fs::File::open(output)
        .map(|f| {
            use std::io::Read;
            let mut buf = Vec::new();
            let _ = f.take(64 * 1024).read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).chars().take(12_000).collect()
        })
        .unwrap_or_default();
    Ok(QdfReport { output: output.to_path_buf(), preview })
}
