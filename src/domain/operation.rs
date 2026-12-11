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
    Rotate { input: PathBuf, pages: PageRange, degrees: i32, output: PathBuf },
    Encrypt { input: PathBuf, output: PathBuf, user_pw: String, owner_pw: String, permissions: Permissions },
    Decrypt { input: PathBuf, output: PathBuf, password: String },
    Optimize { input: PathBuf, output: PathBuf, linearize: bool, object_streams: ObjectStreams },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permissions {
    pub print: PrintLevel,
    pub extract: bool,
    pub modify: ModifyLevel,
    pub annotate: bool,
    pub form: bool,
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
            Self::Info { password: Some(pw), .. } | Self::Validate { password: Some(pw), .. } => {
                Some(pw.as_str())
            }
            _ => None,
        }
    }
}
