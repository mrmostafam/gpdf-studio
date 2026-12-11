use std::path::PathBuf;

use super::page_range::PageRange;

/// One PDF operation. Pure data — command construction lives in infrastructure.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    Info { input: PathBuf, password: Option<String> },
    Validate { input: PathBuf, password: Option<String> },
    Merge { inputs: Vec<PathBuf>, output: PathBuf },
    Split { input: PathBuf, output_dir: PathBuf, per_file: u32, name_template: String },
    Organize { input: PathBuf, pages: PageRange, output: PathBuf },
    Extract { input: PathBuf, pages: PageRange, output: PathBuf },
    Rotate { input: PathBuf, pages: PageRange, degrees: i32, output: PathBuf },
    Overlay { input: PathBuf, overlay_file: PathBuf, under: bool, from: Option<PageRange>, to: Option<PageRange>, repeat: Option<PageRange>, output: PathBuf },
    AddAttachment { input: PathBuf, attachment: PathBuf, filename: Option<String>, description: Option<String>, output: PathBuf },
    ListAttachments { input: PathBuf },
    ShowAttachment { input: PathBuf, key: String },
    Encrypt { input: PathBuf, output: PathBuf, user_pw: String, owner_pw: String, permissions: Permissions },
    CopyEncryption { input: PathBuf, output: PathBuf, source: PathBuf, source_password: Option<String> },
    CopyAttachments { input: PathBuf, source: PathBuf, prefix: Option<String>, output: PathBuf },
    Inspect { input: PathBuf, password: Option<String>, kind: InspectKind },
    Qdf { input: PathBuf, password: Option<String>, output: PathBuf },
    Decrypt { input: PathBuf, output: PathBuf, password: String, remove_restrictions: bool },
    Optimize { input: PathBuf, output: PathBuf, linearize: bool, object_streams: ObjectStreams, recompress_flate: bool, compression_level: Option<u8>, optimize_images: bool, jpeg_quality: Option<u8> },
}

/// Deep-inspection queries (`--show-*`); object id for Object/RawStream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectKind {
    Object(String),
    RawStream(String),
    FilteredStream(String),
    Pages,
    Xref,
    Linearization,
    Encryption,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permissions {
    pub print: PrintLevel,
    pub extract: bool,
    pub modify: ModifyLevel,
    pub annotate: bool,
    pub form: bool,
    pub accessibility: bool,
    pub assemble: bool,
    pub modify_other: bool,
    pub cleartext_metadata: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintLevel { None, Low, Full }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifyLevel { None, Assembly, Form, Annotate, All }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectStreams { Preserve, Disable, Generate }

impl Operation {
    /// The password that must never appear in argv/logs, if this op has one.
    pub fn secret(&self) -> Option<&str> {
        match self {
            Self::Encrypt { user_pw, .. } if !user_pw.is_empty() => Some(user_pw),
            Self::Decrypt { password, .. } => Some(password),
            Self::CopyEncryption { source_password: Some(pw), .. } => Some(pw.as_str()),
            Self::Info { password: Some(pw), .. }
            | Self::Validate { password: Some(pw), .. }
            | Self::Inspect { password: Some(pw), .. }
            | Self::Qdf { password: Some(pw), .. } => Some(pw.as_str()),
            _ => None,
        }
    }
}
