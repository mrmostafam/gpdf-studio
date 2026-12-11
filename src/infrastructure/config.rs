use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Persisted user settings (JSON in the OS config dir).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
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
