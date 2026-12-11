use gpui::{div, rgb, Styled};

/// Premium dark theme tokens. Presentation-only; domain never sees these.
pub struct Theme;

impl Theme {
    pub const BG: u32 = 0x141418;
    pub const SIDEBAR_BG: u32 = 0x1b1b21;
    pub const PANEL_BG: u32 = 0x1e1e26;
    pub const BORDER: u32 = 0x2c2c38;
    pub const ACCENT: u32 = 0x7c5cff;
    pub const TEXT: u32 = 0xf2f2f7;
    pub const TEXT_MUTED: u32 = 0x9a9aad;

    pub fn app_bg() -> gpui::Div {
        div().bg(rgb(Self::BG)).size_full()
    }

    /// Standard bordered content panel used by every tool's status area.
    pub fn panel() -> gpui::Div {
        div()
            .p_5()
            .rounded_md()
            .bg(rgb(Self::PANEL_BG))
            .border_1()
            .border_color(rgb(Self::BORDER))
    }
}
