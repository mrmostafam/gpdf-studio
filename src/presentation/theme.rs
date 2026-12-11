use std::sync::RwLock;

use gpui_kit::{div, rgb, Styled};

static DARK: RwLock<bool> = RwLock::new(true);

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
        Self::pick(0x141418, 0xf4f4f7)
    }
    pub fn sidebar_bg() -> u32 {
        Self::pick(0x1b1b21, 0xe9e9f0)
    }
    pub fn panel_bg() -> u32 {
        Self::pick(0x1e1e26, 0xffffff)
    }
    pub fn border() -> u32 {
        Self::pick(0x2c2c38, 0xd5d5df)
    }
    pub fn accent() -> u32 {
        Self::pick(0x7c5cff, 0x6a4cff)
    }
    pub fn accent_hover() -> u32 {
        Self::pick(0x8f74ff, 0x5a3df0)
    }
    pub fn hover_bg() -> u32 {
        Self::pick(0x2b2b38, 0xe3e3ee)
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
        Self::pick(0x9a9aad, 0x656576)
    }

    pub fn app_bg() -> gpui_kit::Div {
        // Transparent root lets the Windows 11 Mica backdrop show through
        // (WindowOptions.window_background = MicaBackdrop).
        div().size_full()
    }

    /// Standard bordered content panel used by every tool's status area.
    pub fn panel() -> gpui_kit::Div {
        div()
            .p_5()
            .rounded_md()
            .bg(rgb(Self::panel_bg()))
            .border_1()
            .border_color(rgb(Self::border()))
    }
}
