use crate::presentation::theme::Theme;

/// Sidebar tools. Labels/descriptions are localized via `presentation::i18n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Home,
    Merge,
    Split,
    Extract,
    Organize,
    Attachments,
    Overlay,
    Rotate,
    Render,
    Encrypt,
    Decrypt,
    Optimize,
    Info,
    Validate,
    DeepInspect,
    Metadata,
    Settings,
}

impl Tool {
    pub const ALL: [Tool; 17] = [
        Self::Home,
        Self::Merge,
        Self::Split,
        Self::Extract,
        Self::Organize,
        Self::Attachments,
        Self::Overlay,
        Self::Rotate,
        Self::Render,
        Self::Encrypt,
        Self::Decrypt,
        Self::Optimize,
        Self::Info,
        Self::Validate,
        Self::DeepInspect,
        Self::Metadata,
        Self::Settings,
    ];

    /// Sidebar section label (empty = ungrouped, shown at top).
    pub fn section(self) -> &'static str {
        match self {
            Self::Home => "",
            Self::Merge
            | Self::Split
            | Self::Extract
            | Self::Organize
            | Self::Attachments
            | Self::Overlay
            | Self::Rotate
            | Self::Render => "EDIT & ORGANIZE",
            Self::Encrypt | Self::Decrypt | Self::Optimize => "PROTECT & OPTIMIZE",
            Self::Info | Self::Validate | Self::DeepInspect | Self::Metadata => "INSPECT",
            Self::Settings => "SYSTEM",
        }
    }

    /// Accent color per tool category for visual scanning on Home & Palette.
    pub fn category_accent(self) -> u32 {
        match self {
            Self::Encrypt | Self::Decrypt | Self::Optimize => Theme::success(),
            Self::Info | Self::Validate | Self::DeepInspect | Self::Metadata => Theme::info(),
            Self::Settings => Theme::text_muted(),
            _ => Theme::accent(),
        }
    }

    pub fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::Home => Some("Ctrl+1"),
            Self::Merge => Some("Ctrl+2"),
            Self::Split => Some("Ctrl+3"),
            Self::Extract => Some("Ctrl+4"),
            Self::Organize => Some("Ctrl+5"),
            Self::Attachments => Some("Ctrl+6"),
            Self::Overlay => Some("Ctrl+7"),
            Self::Rotate => Some("Ctrl+8"),
            Self::Encrypt => Some("Ctrl+9"),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Merge => "Merge PDF",
            Self::Split => "Split PDF",
            Self::Extract => "Extract Pages",
            Self::Organize => "Organize Pages",
            Self::Attachments => "Attachments",
            Self::Overlay => "Overlay / Underlay",
            Self::Rotate => "Rotate PDF",
            Self::Render => "Render & Extract",
            Self::Encrypt => "Encrypt PDF",
            Self::Decrypt => "Decrypt PDF",
            Self::Optimize => "Optimize PDF",
            Self::Info => "PDF Information",
            Self::Validate => "Validate PDF",
            Self::DeepInspect => "Deep Inspect",
            Self::Metadata => "Metadata & Labels",
            Self::Settings => "Settings",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Home => "All your PDF tools in one place.",
            Self::Merge => "Combine multiple PDFs into one document.",
            Self::Split => "Split a PDF into individual pages or groups.",
            Self::Extract => "Save selected pages as a new PDF.",
            Self::Organize => "Extract, reorder, or remove pages.",
            Self::Attachments => "Add files to a PDF, list them, or extract them.",
            Self::Overlay => "Stamp pages from one PDF onto another.",
            Self::Rotate => "Rotate pages by 90, 180, or 270 degrees.",
            Self::Render => "Render pages to images, extract text or embedded images.",
            Self::Encrypt => "Protect a PDF with AES-256 encryption.",
            Self::Decrypt => "Remove password protection from a PDF you can open.",
            Self::Optimize => "Smaller files and faster opening, by restructuring the PDF.",
            Self::Info => "Inspect pages, version, and encryption status.",
            Self::Validate => "Check a PDF for structural problems.",
            Self::DeepInspect => "Look inside a PDF's structure, or export it as QDF.",
            Self::Metadata => "Edit document details and the page numbers readers see.",
            Self::Settings => "QPDF location and application preferences.",
        }
    }
}
