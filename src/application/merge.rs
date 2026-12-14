use std::path::PathBuf;

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;

/// DTO returned to the presentation layer after a successful merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub output: PathBuf,
    pub input_count: usize,
    pub pages: Option<u32>,
}

/// Merge `inputs` (in order) into `output`. Requires at least two inputs.
/// `password` (when set) unlocks every input — QPDF takes one password per run.
pub fn merge_pdfs(
    engine: &dyn PdfEngine,
    inputs: Vec<PathBuf>,
    output: PathBuf,
    password: Option<&str>,
) -> AppResult<MergeReport> {
    if inputs.len() < 2 {
        return Err(AppError::Other("choose at least two PDF files to merge".into()));
    }
    let input_count = inputs.len();
    let op = Operation::Merge {
        inputs,
        output: output.clone(),
        password: crate::application::engine::password_arg(password),
    };
    engine.run(&op)?;
    let pages = super::get_info(engine, &output).ok().and_then(|i| i.page_count);
    Ok(MergeReport { output, input_count, pages })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::engine::test_support::FakeEngine;

    #[test]
    fn password_flows_into_merge_operation() {
        let fake = FakeEngine::default();
        let _ = merge_pdfs(
            &fake,
            vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")],
            PathBuf::from("out.pdf"),
            Some("pw123"),
        )
        .unwrap();
        let ops = fake.ops.lock().unwrap();
        assert!(matches!(&ops[0], Operation::Merge { password: Some(pw), .. } if pw == "pw123"), "{:?}", ops[0]);
    }
}
