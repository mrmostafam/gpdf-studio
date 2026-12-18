use std::path::PathBuf;

use gpui_kit::ExternalPaths;

use crate::presentation::state::Tool;

/// Filter dropped paths down to PDFs (case-insensitive extension).
pub fn pdf_paths(paths: &ExternalPaths) -> Vec<PathBuf> {
    paths
        .paths()
        .iter()
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .cloned()
        .collect()
}

/// Tools offered in the drop picker: every tool except Home and Settings,
/// in `Tool::ALL` order (already grouped by section).
/// PDF paths from command-line args (open-with from Explorer): skip flags,
/// keep only `.pdf` (case-insensitive), preserve order. Takes `OsString`
/// so non-UTF8 paths cannot panic the way `env::args()` would.
pub fn pdf_paths_from_args(args: &[std::ffi::OsString]) -> Vec<PathBuf> {
    args.iter()
        .filter(|a| !a.to_string_lossy().starts_with('-'))
        .filter(|a| {
            std::path::Path::new(a)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("pdf"))
        })
        .map(PathBuf::from)
        .collect()
}

pub fn drop_targets() -> Vec<Tool> {
    Tool::ALL
        .into_iter()
        .filter(|t| !matches!(t, Tool::Home | Tool::Settings))
        .collect()
}

/// Tools that process every dropped file (Merge + batch-capable tools).
pub fn is_batch_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Merge
            | Tool::Rotate
            | Tool::Optimize
            | Tool::Encrypt
            | Tool::Decrypt
            | Tool::Extract
            | Tool::Organize
            | Tool::Split
            | Tool::Overlay
            | Tool::Attachments
    )
}

/// Files a tool receives from a drop: batch tools take all, every other
/// tool takes only the first.
pub fn files_for_tool(tool: Tool, pdfs: Vec<PathBuf>) -> Vec<PathBuf> {
    if is_batch_tool(tool) {
        pdfs
    } else {
        pdfs.into_iter().take(1).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::state::Tool;

    #[test]
    fn drop_targets_exclude_home_and_settings() {
        let targets = drop_targets();
        assert_eq!(targets.len(), 15);
        assert!(!targets.contains(&Tool::Home));
        assert!(!targets.contains(&Tool::Settings));
        assert_eq!(targets.first(), Some(&Tool::Merge));
    }

    #[test]
    fn pdf_paths_from_args_keeps_only_pdfs() {
        let args: Vec<std::ffi::OsString> = ["gpdf-studio.exe", "a.PDF", "--flag", "b.txt", "c.pdf", "-x.pdf"]
            .iter()
            .map(|s| std::ffi::OsString::from(s))
            .collect();
        assert_eq!(
            pdf_paths_from_args(&args),
            vec![PathBuf::from("a.PDF"), PathBuf::from("c.pdf")]
        );
        assert!(pdf_paths_from_args(&[]).is_empty());
    }

    #[test]
    fn files_for_tool_merge_keeps_all_others_first_only() {
        let pdfs = || vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")];
        assert_eq!(files_for_tool(Tool::Merge, pdfs()).len(), 2);
        for batch in [
            Tool::Rotate,
            Tool::Optimize,
            Tool::Encrypt,
            Tool::Decrypt,
            Tool::Extract,
            Tool::Organize,
            Tool::Split,
            Tool::Overlay,
            Tool::Attachments,
        ] {
            assert_eq!(files_for_tool(batch, pdfs()).len(), 2, "{batch:?} is a batch tool");
        }
        assert_eq!(
            files_for_tool(Tool::Info, pdfs()),
            vec![PathBuf::from("a.pdf")]
        );
        assert!(files_for_tool(Tool::Info, Vec::new()).is_empty());
    }
}
