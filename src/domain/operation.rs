use std::path::PathBuf;

use super::page_range::PageRange;

/// One PDF operation. Pure data — command construction lives in infrastructure.
#[derive(Debug, Clone, PartialEq)]
pub enum Operation {
    Info { input: PathBuf, password: Option<String> },
    Validate { input: PathBuf, password: Option<String> },
    Merge { inputs: Vec<PathBuf>, output: PathBuf, password: Option<String> },
    Split { input: PathBuf, output_dir: PathBuf, per_file: u32, name_template: String, password: Option<String> },
    Organize { input: PathBuf, pages: PageRange, output: PathBuf, password: Option<String> },
    Extract { input: PathBuf, pages: PageRange, output: PathBuf, password: Option<String> },
    Rotate { input: PathBuf, pages: PageRange, degrees: i32, output: PathBuf, password: Option<String> },
    Overlay { input: PathBuf, overlay_file: PathBuf, under: bool, from: Option<PageRange>, to: Option<PageRange>, repeat: Option<PageRange>, output: PathBuf, password: Option<String> },
    AddAttachment { input: PathBuf, attachment: PathBuf, filename: Option<String>, description: Option<String>, output: PathBuf, password: Option<String> },
    ListAttachments { input: PathBuf, password: Option<String> },
    ShowAttachment { input: PathBuf, key: String, password: Option<String> },
    Encrypt { input: PathBuf, output: PathBuf, user_pw: String, owner_pw: String, permissions: Permissions },
    CopyEncryption { input: PathBuf, output: PathBuf, source: PathBuf, source_password: Option<String> },
    CopyAttachments { input: PathBuf, source: PathBuf, prefix: Option<String>, output: PathBuf, password: Option<String> },
    Inspect { input: PathBuf, password: Option<String>, kind: InspectKind },
    Qdf { input: PathBuf, password: Option<String>, output: PathBuf },
    UpdateInfo { input: PathBuf, output: PathBuf, fields: Vec<(String, String)>, password: Option<String> },
    SetPageLabels { input: PathBuf, output: PathBuf, specs: Vec<String>, password: Option<String> },
    Decrypt { input: PathBuf, output: PathBuf, password: String, remove_restrictions: bool },
    Optimize { input: PathBuf, output: PathBuf, linearize: bool, object_streams: ObjectStreams, recompress_flate: bool, compression_level: Option<u8>, optimize_images: bool, jpeg_quality: Option<u8>, password: Option<String> },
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

impl Permissions {
    /// Everything allowed.
    pub fn preset_full() -> Self {
        Self {
            print: PrintLevel::Full,
            extract: true,
            modify: ModifyLevel::All,
            annotate: true,
            form: true,
            accessibility: true,
            assemble: true,
            modify_other: true,
            cleartext_metadata: false,
        }
    }

    /// Read/print/fill-forms only; no editing or assembly.
    pub fn preset_restrict_editing() -> Self {
        Self {
            print: PrintLevel::Full,
            extract: true,
            modify: ModifyLevel::None,
            annotate: false,
            form: true,
            accessibility: true,
            assemble: false,
            modify_other: false,
            cleartext_metadata: false,
        }
    }

    /// Low-quality print only; no copying or editing (accessibility stays on).
    pub fn preset_restrict_copy() -> Self {
        Self {
            print: PrintLevel::Low,
            extract: false,
            modify: ModifyLevel::None,
            annotate: false,
            form: false,
            accessibility: true,
            assemble: false,
            modify_other: false,
            cleartext_metadata: false,
        }
    }
}

/// Named optimize strategies (the numeric level/quality text fields are
/// user-controlled and intentionally not part of a preset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptimizeSettings {
    pub linearize: bool,
    pub object_streams: ObjectStreams,
    pub recompress_flate: bool,
    pub optimize_images: bool,
}

impl OptimizeSettings {
    pub fn balanced() -> Self {
        Self {
            linearize: true,
            object_streams: ObjectStreams::Generate,
            recompress_flate: false,
            optimize_images: false,
        }
    }

    pub fn smaller() -> Self {
        Self {
            linearize: true,
            object_streams: ObjectStreams::Generate,
            recompress_flate: true,
            optimize_images: true,
        }
    }

    pub fn structure_only() -> Self {
        Self {
            linearize: false,
            object_streams: ObjectStreams::Preserve,
            recompress_flate: false,
            optimize_images: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintLevel { None, Low, Full }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifyLevel { None, Assembly, Form, Annotate, All }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectStreams { Preserve, Disable, Generate }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_presets_match_their_names() {
        let full = Permissions::preset_full();
        assert_eq!(full.print, PrintLevel::Full);
        assert_eq!(full.modify, ModifyLevel::All);
        assert!(full.extract && full.annotate && full.assemble && full.modify_other);

        let editing = Permissions::preset_restrict_editing();
        assert_eq!(editing.modify, ModifyLevel::None);
        assert!(!editing.annotate && !editing.assemble && !editing.modify_other);
        assert!(editing.extract && editing.form);
        assert_eq!(editing.print, PrintLevel::Full);

        let copy = Permissions::preset_restrict_copy();
        assert_eq!(copy.print, PrintLevel::Low);
        assert!(!copy.extract && !copy.form && !copy.annotate);
        assert_eq!(copy.modify, ModifyLevel::None);
        assert!(copy.accessibility, "screen-reader extraction stays on");
    }

    #[test]
    fn encrypt_owner_only_password_is_still_a_secret() {
        // Owner-only encryption (no user password) must still route through
        // the @argfile path: the owner password must never reach argv.
        let op = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: String::new(),
            owner_pw: "owner-secret".into(),
            permissions: Permissions::preset_full(),
        };
        assert_eq!(op.secrets(), vec!["owner-secret"]);
        let both = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: "open".into(),
            owner_pw: "owner-secret".into(),
            permissions: Permissions::preset_full(),
        };
        assert_eq!(both.secrets(), vec!["open", "owner-secret"], "both passwords must be redacted");
    }

    #[test]
    fn optimize_presets_match_their_names() {
        let balanced = OptimizeSettings::balanced();
        assert!(balanced.linearize);
        assert_eq!(balanced.object_streams, ObjectStreams::Generate);
        assert!(!balanced.recompress_flate && !balanced.optimize_images);

        let smaller = OptimizeSettings::smaller();
        assert!(smaller.linearize && smaller.recompress_flate && smaller.optimize_images);

        let structure = OptimizeSettings::structure_only();
        assert!(!structure.linearize);
        assert_eq!(structure.object_streams, ObjectStreams::Preserve);
        assert!(!structure.recompress_flate && !structure.optimize_images);
    }
}

impl Operation {
    /// Every password that must never appear in argv/logs. Encrypt carries
    /// two (user + owner); owner-only encryption must stay secret too, or
    /// the engine would pass it on the command line.
    pub fn secrets(&self) -> Vec<&str> {
        match self {
            Self::Encrypt { user_pw, owner_pw, .. } => [user_pw.as_str(), owner_pw.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect(),
            Self::Decrypt { password, .. } => vec![password.as_str()],
            Self::CopyEncryption { source_password: Some(pw), .. } => vec![pw.as_str()],
            Self::Info { password: Some(pw), .. }
            | Self::Validate { password: Some(pw), .. }
            | Self::Inspect { password: Some(pw), .. }
            | Self::UpdateInfo { password: Some(pw), .. }
            | Self::SetPageLabels { password: Some(pw), .. }
            | Self::Merge { password: Some(pw), .. }
            | Self::Split { password: Some(pw), .. }
            | Self::Organize { password: Some(pw), .. }
            | Self::Extract { password: Some(pw), .. }
            | Self::Rotate { password: Some(pw), .. }
            | Self::Overlay { password: Some(pw), .. }
            | Self::AddAttachment { password: Some(pw), .. }
            | Self::ListAttachments { password: Some(pw), .. }
            | Self::ShowAttachment { password: Some(pw), .. }
            | Self::CopyAttachments { password: Some(pw), .. }
            | Self::Optimize { password: Some(pw), .. }
            | Self::Qdf { password: Some(pw), .. } => vec![pw.as_str()],
            _ => Vec::new(),
        }
    }
}
