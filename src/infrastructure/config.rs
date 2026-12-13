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

/// Load settings; missing/corrupt file yields defaults.
pub fn load() -> Settings {
    let Some(path) = settings_path() else { return Settings::default() };
    let Ok(text) = std::fs::read_to_string(&path) else { return Settings::default() };
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).unwrap_or_default()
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
}

/// Save settings, creating the config directory as needed.
pub fn save(settings: &Settings) -> std::io::Result<()> {
    let Some(path) = settings_path() else {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir"));
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(settings)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(&path, text)
}
