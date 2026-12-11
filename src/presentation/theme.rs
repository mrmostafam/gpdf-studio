use std::sync::RwLock;

use gpui_kit::{div, rgb, Styled};

static DARK: RwLock<bool> = RwLock::new(true);
static ACCENT_OVERRIDE: RwLock<Option<u32>> = RwLock::new(None);
static FOLLOW_SYSTEM_ACCENT: RwLock<bool> = RwLock::new(false);

/// Premium theme tokens. Presentation-only; domain never sees these.
/// Values switch live between dark (default) and light.
pub struct Theme;

impl Theme {
    pub fn set_dark(dark: bool) {
        *DARK.write().unwrap() = dark;
    }

    pub fn is_dark() -> bool {
        *DARK.read().unwrap()
    }

    fn pick(dark: u32, light: u32) -> u32 {
        if Self::is_dark() { dark } else { light }
    }

    pub fn bg() -> u32 {
        Self::pick(0x0e0e13, 0xf2f2f6)
    }
    pub fn sidebar_bg() -> u32 {
        Self::pick(0x17171d, 0xe7e7ef)
    }
    pub fn panel_bg() -> u32 {
        Self::pick(0x22222d, 0xffffff)
    }
    pub fn border() -> u32 {
        Self::pick(0x343442, 0xd9d9e4)
    }
    pub fn accent() -> u32 {
        if *FOLLOW_SYSTEM_ACCENT.read().unwrap() {
            if let Some(c) = *ACCENT_OVERRIDE.read().unwrap() {
                return c;
            }
        }
        Self::pick(0x7c5cff, 0x6a4cff)
    }

    pub fn set_follow_system_accent(follow: bool) {
        *FOLLOW_SYSTEM_ACCENT.write().unwrap() = follow;
    }

    pub fn follows_system_accent() -> bool {
        *FOLLOW_SYSTEM_ACCENT.read().unwrap()
    }

    /// Override the accent (e.g. from the Windows system accent color).
    pub fn set_system_accent(color: Option<u32>) {
        *ACCENT_OVERRIDE.write().unwrap() = color;
    }

    /// Read the Windows accent color from the registry (best-effort).
    #[cfg(windows)]
    pub fn detect_system_accent() -> Option<u32> {
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\DWM",
                "/v",
                "AccentColor",
            ])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for tok in text.split_whitespace() {
            if tok.len() == 10 && tok.starts_with("0x") {
                if let Ok(v) = u32::from_str_radix(&tok[2..], 16) {
                    return Some(v & 0x00FF_FFFF);
                }
            }
        }
        None
    }
    pub fn accent_hover() -> u32 {
        Self::pick(0x8f74ff, 0x5a3df0)
    }
    pub fn hover_bg() -> u32 {
        Self::pick(0x2c2c3a, 0xe4e4f0)
    }
    /// Accent color at ~18% alpha (gpui rgba is RRGGBBAA) for selected tiles.
    pub fn accent_tint() -> u32 {
        (Self::accent() << 8) | 0x2e
    }

    /// Accent color at ~8% alpha for subtle large-area tints (drop zones).
    pub fn accent_tint_soft() -> u32 {
        (Self::accent() << 8) | 0x14
    }
    pub fn success() -> u32 {
        0x46a758
    }
    pub fn warning() -> u32 {
        0xf5b83d
    }
    pub fn error() -> u32 {
        0xe5484d
    }
    pub fn text() -> u32 {
        Self::pick(0xf2f2f7, 0x17171f)
    }
    pub fn text_muted() -> u32 {
        Self::pick(0xa8a8bc, 0x5f5f73)
    }

    pub fn app_bg() -> gpui_kit::Div {
        // Transparent root lets the Windows 11 Mica backdrop show through in
        // dark mode; in light mode Mica follows the system (possibly dark),
        // so use a solid light background to match the theme.
        if Self::is_dark() {
            div().size_full()
        } else {
            div().bg(rgb(Self::bg())).size_full()
        }
    }

    /// Standard bordered content panel used by every tool's status area.
    pub fn panel() -> gpui_kit::Div {
        div()
            .p_5()
            .rounded_md()
            .bg(rgb(Self::panel_bg()))
            .border_1()
            .border_color(rgb(Self::border()))
            .shadow_sm()
    }
}
