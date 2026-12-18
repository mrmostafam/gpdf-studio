use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;
use crate::domain::page_range::PageRange;

/// DTO returned after a successful overlay/underlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayReport {
    pub output: PathBuf,
    pub under: bool,
}

/// Place pages from `overlay_file` over (`under == false`) or under the
/// input document, per the optional page ranges.
#[allow(clippy::too_many_arguments)]
pub fn overlay_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    overlay_file: &Path,
    under: bool,
    from: Option<PageRange>,
    to: Option<PageRange>,
    repeat: Option<PageRange>,
    output: &Path,
    password: Option<&str>,
) -> AppResult<OverlayReport> {
    let pw = crate::application::engine::password_arg(password);
    if let Some(r) = &from {
        // Same password file unlocks the overlay too when it shares the
        // main file's password; with a different one the probe reports an
        // unknown count and QPDF surfaces the real error.
        let n = super::get_info_with_password(engine, overlay_file, pw.as_deref()).ok().and_then(|i| i.page_count);
        r.validate(n)?;
    }
    if let Some(r) = &to {
        // `password` unlocks the main input (QPDF's --password-file); the
        // overlay file itself is opened without one.
        let n = super::get_info_with_password(engine, input, pw.as_deref())
            .ok()
            .and_then(|i| i.page_count);
        r.validate(n)?;
    }
    let op = Operation::Overlay {
        input: input.to_path_buf(),
        overlay_file: overlay_file.to_path_buf(),
        under,
        from,
        to,
        repeat,
        output: output.to_path_buf(),
        password: pw,
    };
    engine.run(&op)?;
    Ok(OverlayReport { output: output.to_path_buf(), under })
}
