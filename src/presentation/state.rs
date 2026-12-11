/// Sidebar tools. Labels/descriptions are presentation strings (i18n later).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Home,
    Merge,
    Split,
    Organize,
    Rotate,
    Encrypt,
    Decrypt,
    Optimize,
    Info,
    Validate,
    Settings,
}

impl Tool {
    pub const ALL: [Tool; 11] = [
        Self::Home,
        Self::Merge,
        Self::Split,
        Self::Organize,
        Self::Rotate,
        Self::Encrypt,
        Self::Decrypt,
        Self::Optimize,
        Self::Info,
        Self::Validate,
        Self::Settings,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Merge => "Merge PDF",
            Self::Split => "Split PDF",
            Self::Organize => "Organize Pages",
            Self::Rotate => "Rotate PDF",
            Self::Encrypt => "Encrypt PDF",
            Self::Decrypt => "Decrypt PDF",
            Self::Optimize => "Optimize PDF",
            Self::Info => "PDF Information",
            Self::Validate => "Validate PDF",
            Self::Settings => "Settings",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Home => "All your PDF tools in one place.",
            Self::Merge => "Combine multiple PDFs into one document.",
            Self::Split => "Split a PDF into individual pages or groups.",
            Self::Organize => "Extract, reorder, or remove pages.",
            Self::Rotate => "Rotate pages by 90, 180, or 270 degrees.",
            Self::Encrypt => "Protect a PDF with AES-256 encryption.",
            Self::Decrypt => "Remove password protection from a PDF you can open.",
            Self::Optimize => "Linearize and restructure for smaller, faster PDFs.",
            Self::Info => "Inspect pages, version, and encryption status.",
            Self::Validate => "Check a PDF for structural problems.",
            Self::Settings => "QPDF location and application preferences.",
        }
    }
}
