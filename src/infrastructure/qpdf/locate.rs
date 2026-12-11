use std::path::{Path, PathBuf};

use crate::domain::error::{AppError, AppResult};
use crate::infrastructure::qpdf::runner::ProcessRunner;

/// Minimum QPDF with `--file=`/`--range=` page syntax and the new
/// `--user-password/--owner-password/--bits` encrypt form.
pub const MIN_VERSION: (u32, u32, u32) = (11, 7, 0);

const EXE_NAMES: &[&str] = if cfg!(windows) { &["qpdf.exe", "qpdf"] } else { &["qpdf"] };

fn exists(p: &Path) -> bool {
    p.is_file()
}

/// Find the QPDF executable: configured path → next to our exe → PATH →
/// well-known install dirs (Windows `C:\Program Files\qpdf*`).
pub fn locate(configured: Option<&Path>) -> AppResult<PathBuf> {
    if let Some(p) = configured {
        if exists(p) {
            return Ok(p.to_path_buf());
        }
        return Err(AppError::Other(format!("configured QPDF path not found: {}", p.display())));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in EXE_NAMES {
                let candidate = dir.join(name);
                if exists(&candidate) {
                    return Ok(candidate);
                }
            }
        }
    }
    if let Some(p) = search_path() {
        return Ok(p);
    }
    if cfg!(windows) {
        if let Some(p) = search_windows_installs() {
            return Ok(p);
        }
    }
    Err(AppError::QpdfNotFound)
}

fn search_path() -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in EXE_NAMES {
            let candidate = dir.join(name);
            if exists(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(windows)]
fn search_windows_installs() -> Option<PathBuf> {
    let root = Path::new(r"C:\Program Files");
    for entry in std::fs::read_dir(root).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("qpdf") {
            let candidate = entry.path().join("bin").join("qpdf.exe");
            if exists(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Run `<exe> --version` and parse `qpdf version X.Y.Z`.
pub fn detect_version(exe: &Path, runner: &dyn ProcessRunner) -> AppResult<(u32, u32, u32)> {
    let out = runner.run(exe, &[std::ffi::OsString::from("--version")])?;
    parse_version(&out.stdout)
        .ok_or_else(|| AppError::Other(format!("cannot parse QPDF version from: {}", out.stdout.trim())))
}

pub fn check_supported(version: (u32, u32, u32)) -> AppResult<()> {
    if version < MIN_VERSION {
        return Err(AppError::QpdfVersionUnsupported {
            found: format!("{}.{}.{}", version.0, version.1, version.2),
            min: format!("{}.{}.{}", MIN_VERSION.0, MIN_VERSION.1, MIN_VERSION.2),
        });
    }
    Ok(())
}

pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("qpdf version ") {
            let mut parts = rest.split('.');
            let major: u32 = parts.next()?.parse().ok()?;
            let minor: u32 = parts.next()?.parse().ok()?;
            let patch: u32 = parts.next()?.trim().parse().unwrap_or(0);
            return Some((major, minor, patch));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_version_output() {
        assert_eq!(parse_version("qpdf version 12.4.1\nRun qpdf --copyright"), Some((12, 4, 1)));
        assert_eq!(parse_version("garbage"), None);
    }

    #[test]
    fn rejects_old_versions() {
        assert!(check_supported((11, 6, 9)).is_err());
        assert!(check_supported((11, 7, 0)).is_ok());
        assert!(check_supported((12, 0, 0)).is_ok());
    }
}
