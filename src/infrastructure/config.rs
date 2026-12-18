use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Persisted user settings (JSON in the OS config dir).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    pub qpdf_path: Option<PathBuf>,
    /// "en" (default) or "ar".
    #[serde(default)]
    pub lang: Option<String>,
    /// "dark" (default) or "light".
    #[serde(default)]
    pub theme: Option<String>,
    /// Follow the Windows system accent color instead of the brand violet.
    #[serde(default)]
    pub accent_system: Option<bool>,
    /// Named accent preset: "violet" | "blue" | "emerald" | "amber" | "rose" | "system".
    #[serde(default)]
    pub accent_preset: Option<String>,
    /// Recently opened PDFs (newest first, capped at `RECENT_CAP`).
    #[serde(default)]
    pub recent_files: Vec<PathBuf>,
    /// Recent operations (newest first, capped at `HISTORY_CAP`).
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    /// Last window bounds, restored on startup.
    #[serde(default)]
    pub window: Option<WindowState>,
    /// Open the output file after a successful operation.
    #[serde(default)]
    pub open_output_after: bool,
    /// Disable page-transition animation.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Last-used non-sensitive options per tool (survive restarts).
    /// Passwords are never stored here.
    #[serde(default)]
    pub last_options: std::collections::BTreeMap<String, serde_json::Value>,
}

/// Persisted window position/size (physical pixels as floats).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub const RECENT_CAP: usize = 10;
pub const HISTORY_CAP: usize = 20;

/// One completed operation, shown on Home.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub tool: String,
    #[serde(default)]
    pub input: Option<PathBuf>,
    #[serde(default)]
    pub output: Option<PathBuf>,
    pub ok: bool,
}

/// Insert `path` at the front (deduplicated), capped at `RECENT_CAP`.
pub fn push_recent(list: &mut Vec<PathBuf>, path: PathBuf) {
    list.retain(|p| p != &path);
    list.insert(0, path);
    list.truncate(RECENT_CAP);
}

/// Insert `entry` at the front, capped at `HISTORY_CAP`.
pub fn push_history(list: &mut Vec<HistoryEntry>, entry: HistoryEntry) {
    list.insert(0, entry);
    list.truncate(HISTORY_CAP);
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("gpdf-studio").join("settings.json"))
}

/// Load settings; missing/corrupt file yields defaults. Results are cached
/// by (path, mtime, length) so render paths can call this per frame without
/// re-reading the file; `save_to` refreshes the cache entry it just wrote.
pub fn load() -> Settings {
    match settings_path() {
        Some(path) => load_cached(&path),
        None => Settings::default(),
    }
}

static LOAD_CACHE: std::sync::Mutex<Option<(PathBuf, std::time::SystemTime, u64, Settings)>> =
    std::sync::Mutex::new(None);

fn load_cached(path: &std::path::Path) -> Settings {
    let stamp = std::fs::metadata(path).and_then(|m| Ok((m.modified()?, m.len())));
    if let Ok((mtime, len)) = stamp {
        let cache = LOAD_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((p, m, l, s)) = &*cache {
            if p.as_path() == path && *m == mtime && *l == len {
                return s.clone();
            }
        }
    }
    let settings = load_from(path);
    if let Ok((mtime, len)) = std::fs::metadata(path).and_then(|m| Ok((m.modified()?, m.len()))) {
        let mut cache = LOAD_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        *cache = Some((path.to_path_buf(), mtime, len, settings.clone()));
    }
    settings
}

fn cache_store(path: &std::path::Path, settings: &Settings) {
    if let Ok((mtime, len)) = std::fs::metadata(path).and_then(|m| Ok((m.modified()?, m.len()))) {
        let mut cache = LOAD_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        *cache = Some((path.to_path_buf(), mtime, len, settings.clone()));
    }
}

fn load_from(path: &std::path::Path) -> Settings {
    let Ok(text) = std::fs::read_to_string(path) else { return Settings::default() };
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).unwrap_or_default()
}

/// Serializes load-modify-save cycles so concurrent writers (UI thread and
/// background batch threads) cannot clobber each other's updates.
static SETTINGS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Load, mutate, and save settings as one locked step.
pub fn update_settings(f: impl FnOnce(&mut Settings)) -> std::io::Result<()> {
    match settings_path() {
        Some(path) => update_at(&path, f),
        None => Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir")),
    }
}

fn update_at(path: &std::path::Path, f: impl FnOnce(&mut Settings)) -> std::io::Result<()> {
    let _guard = SETTINGS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load_from(path);
    f(&mut s);
    save_to(path, &s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_dedupes_moves_to_front_and_caps() {
        let mut v: Vec<PathBuf> = Vec::new();
        for i in 0..12 {
            push_recent(&mut v, PathBuf::from(format!("f{i}.pdf")));
        }
        assert_eq!(v.len(), RECENT_CAP);
        assert_eq!(v[0], PathBuf::from("f11.pdf"));
        push_recent(&mut v, PathBuf::from("f11.pdf"));
        assert_eq!(v.len(), RECENT_CAP);
        assert_eq!(v[0], PathBuf::from("f11.pdf"));
        push_recent(&mut v, PathBuf::from("f5.pdf"));
        assert_eq!(v[0], PathBuf::from("f5.pdf"));
        assert_eq!(v.len(), RECENT_CAP);
    }

    #[test]
    fn history_caps_newest_first() {
        let mut v: Vec<HistoryEntry> = Vec::new();
        for i in 0..25 {
            push_history(&mut v, HistoryEntry { tool: format!("t{i}"), input: None, output: None, ok: true });
        }
        assert_eq!(v.len(), HISTORY_CAP);
        assert_eq!(v[0].tool, "t24");
    }

    fn temp_settings_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("gpdf-config-test-{tag}-{}.json", std::process::id()))
    }

    #[test]
    fn save_to_is_atomic_and_roundtrips_without_temp_leftovers() {
        let path = temp_settings_path("atomic");
        let dir = path.parent().unwrap().to_path_buf();
        let mut s = Settings::default();
        s.theme = Some("light".into());
        push_recent(&mut s.recent_files, PathBuf::from("a.pdf"));

        save_to(&path, &s).unwrap();

        assert_eq!(load_from(&path), s);
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".tmp") && n.contains("gpdf-config-test-atomic"))
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_from_corrupt_or_missing_yields_defaults() {
        let path = temp_settings_path("corrupt");
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(load_from(&path), Settings::default());
        let _ = std::fs::remove_file(&path);
        assert_eq!(load_from(&temp_settings_path("missing")), Settings::default());
    }

    #[test]
    fn load_cached_sees_latest_save() {
        let path = temp_settings_path("cached");
        let mut s = Settings::default();
        s.theme = Some("light".into());
        save_to(&path, &s).unwrap();
        assert_eq!(load_cached(&path), s);
        s.theme = Some("dark".into());
        save_to(&path, &s).unwrap();
        assert_eq!(load_cached(&path).theme.as_deref(), Some("dark"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn update_at_accumulates_instead_of_clobbering() {
        let path = temp_settings_path("update");
        let _ = std::fs::remove_file(&path);
        update_at(&path, |s| s.theme = Some("dark".into())).unwrap();
        update_at(&path, |s| push_recent(&mut s.recent_files, PathBuf::from("b.pdf"))).unwrap();
        let s = load_from(&path);
        assert_eq!(s.theme.as_deref(), Some("dark"));
        assert_eq!(s.recent_files, vec![PathBuf::from("b.pdf")]);
        let _ = std::fs::remove_file(&path);
    }
}

/// Write settings atomically: serialize to a sibling temp file, then rename
/// over the target, so a crash mid-write can never leave corrupt JSON.
fn save_to(path: &std::path::Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(settings)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    // Per-process temp name: two instances saving at once must not rename
    // each other's half-written sibling.
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    cache_store(path, settings);
    Ok(())
}
