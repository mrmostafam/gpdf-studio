use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::Operation;
use crate::domain::page_range::PageRange;

/// DTO returned after a successful extract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub output: PathBuf,
    pub pages_kept: Option<u32>,
}

/// Extract `pages` (in order, duplicates allowed) from `input` into `output`.
pub fn extract_pages(
    engine: &dyn PdfEngine,
    input: &Path,
    pages: PageRange,
    output: &Path,
    password: Option<&str>,
) -> AppResult<ExtractReport> {
    let pw = crate::application::engine::password_arg(password);
    // Password-aware probe: encrypted inputs must still get range-checked.
    let page_count = super::get_info_with_password(engine, input, pw.as_deref()).ok().and_then(|i| i.page_count);
    pages.validate(page_count)?;
    let op = Operation::Extract {
        input: input.to_path_buf(),
        pages,
        output: output.to_path_buf(),
        password: pw,
    };
    engine.run(&op)?;
    let pages_kept = super::get_info(engine, output).ok().and_then(|i| i.page_count);
    Ok(ExtractReport { output: output.to_path_buf(), pages_kept })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::engine::test_support::FakeEngine;
    use std::path::PathBuf;

    #[test]
    fn range_probe_uses_the_supplied_password() {
        // Encrypted input: without the password the probe reports no page
        // count and validate() silently passes any range.
        let fake = FakeEngine::default();
        let _ = extract_pages(&fake, &PathBuf::from("in.pdf"), PageRange::parse("99").unwrap(), &PathBuf::from("out.pdf"), Some("pw123"));
        let ops = fake.ops.lock().unwrap();
        assert!(
            matches!(&ops[0], Operation::Info { password: Some(pw), .. } if pw == "pw123"),
            "first op must be the password-aware probe, got {:?}", ops[0]
        );
    }
}
