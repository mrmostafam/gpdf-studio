/// Sidebar tools. Labels/descriptions are presentation strings (i18n later).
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
    Encrypt,
    Decrypt,
    Optimize,
    Info,
    Validate,
    DeepInspect,
    Settings,
}

impl Tool {
    pub const ALL: [Tool; 15] = [
        Self::Home,
        Self::Merge,
        Self::Split,
        Self::Extract,
        Self::Organize,
        Self::Attachments,
        Self::Overlay,
        Self::Rotate,
        Self::Encrypt,
        Self::Decrypt,
        Self::Optimize,
        Self::Info,
        Self::Validate,
        Self::DeepInspect,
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
            | Self::Encrypt
            | Self::Decrypt
            | Self::Optimize => "TOOLS",
            Self::Info | Self::Validate | Self::DeepInspect => "INSPECT",
            Self::Settings => "SYSTEM",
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
            Self::Encrypt => "Encrypt PDF",
            Self::Decrypt => "Decrypt PDF",
            Self::Optimize => "Optimize PDF",
            Self::Info => "PDF Information",
            Self::Validate => "Validate PDF",
            Self::DeepInspect => "Deep Inspect",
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
            Self::Attachments => "Embed files in a PDF, list, and extract them.",
            Self::Overlay => "Stamp pages from one PDF onto another.",
            Self::Rotate => "Rotate pages by 90, 180, or 270 degrees.",
            Self::Encrypt => "Protect a PDF with AES-256 encryption.",
            Self::Decrypt => "Remove password protection from a PDF you can open.",
            Self::Optimize => "Linearize and restructure for smaller, faster PDFs.",
            Self::Info => "Inspect pages, version, and encryption status.",
            Self::Validate => "Check a PDF for structural problems.",
            Self::DeepInspect => "Inspect objects, xref, streams, and export QDF.",
            Self::Settings => "QPDF location and application preferences.",
        }
    }
}
