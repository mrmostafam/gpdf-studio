use std::sync::RwLock;

use gpui_kit::{div, rgb, rgba, Styled};

static DARK: RwLock<bool> = RwLock::new(true);
static REDUCE_MOTION: RwLock<bool> = RwLock::new(false);
static ACCENT_OVERRIDE: RwLock<Option<u32>> = RwLock::new(None);
static ACCENT_PRESET: RwLock<AccentPreset> = RwLock::new(AccentPreset::Violet);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    Violet,
    Blue,
    Emerald,
    Amber,
    Rose,
    System,
}

impl AccentPreset {
    pub const ALL: [Self; 6] = [
        Self::Violet,
        Self::Blue,
        Self::Emerald,
        Self::Amber,
        Self::Rose,
        Self::System,
    ];

    pub fn from_key(key: &str) -> Self {
        match key {
            "blue" => Self::Blue,
            "emerald" => Self::Emerald,
            "amber" => Self::Amber,
            "rose" => Self::Rose,
            "system" => Self::System,
            _ => Self::Violet,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Violet => "violet",
            Self::Blue => "blue",
            Self::Emerald => "emerald",
            Self::Amber => "amber",
            Self::Rose => "rose",
            Self::System => "system",
        }
    }

    pub fn swatch(self) -> u32 {
        match self {
            Self::Violet => 0x7c5cff,
            Self::Blue => 0x3b82f6,
            Self::Emerald => 0x10b981,
            Self::Amber => 0xf59e0b,
            Self::Rose => 0xf43f5e,
            Self::System => ACCENT_OVERRIDE.read().unwrap_or_else(|e| e.into_inner()).unwrap_or(0x7c5cff),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AccentPreset, Theme};

    fn lum(hex: u32) -> f64 {
        let f = |c: u32| -> f64 {
            let c = ((hex >> c) & 0xff) as f64 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }
    fn cr(a: u32, b: u32) -> f64 {
        let (hi, lo) = (lum(a).max(lum(b)), lum(a).min(lum(b)));
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn text_and_primary_button_contrast_is_wcag_aa() {
        for dark in [true, false] {
            Theme::set_dark(dark);
            for (what, fg, bg) in [
                ("text/panel", Theme::text(), Theme::panel_bg()),
                ("muted/panel", Theme::text_muted(), Theme::panel_bg()),
                ("dim/panel", Theme::text_dim(), Theme::panel_bg()),
                ("dim/control", Theme::text_dim(), Theme::control_bg()),
                ("muted/control", Theme::text_muted(), Theme::control_bg()),
                ("success/panel", Theme::success(), Theme::panel_bg()),
                ("warning/panel", Theme::warning(), Theme::panel_bg()),
                ("error/panel", Theme::error(), Theme::panel_bg()),
                ("info/panel", Theme::info(), Theme::panel_bg()),
            ] {
                assert!(cr(fg, bg) >= 4.5, "{what} dark={dark}: {:.2}", cr(fg, bg));
            }
            // Status banners render status text on the status tint over the
            // canvas (workspace) — that composite is the real surface, so it
            // must clear AA too, not just the bare panel.
            fn blend(tint_rgba: u32, bg: u32) -> u32 {
                let a = (tint_rgba & 0xff) as f64 / 255.0;
                let fg = tint_rgba >> 8;
                let ch = |s: u32| -> u32 {
                    (((fg >> s) & 0xff) as f64 * a + ((bg >> s) & 0xff) as f64 * (1.0 - a)).round() as u32
                };
                (ch(16) << 16) | (ch(8) << 8) | ch(0)
            }
            for (what, fg, tint) in [
                ("success", Theme::success(), Theme::success_tint()),
                ("warning", Theme::warning(), Theme::warning_tint()),
                ("error", Theme::error(), Theme::error_tint()),
                ("info", Theme::info(), Theme::info_tint()),
            ] {
                for (surface, bg) in [("canvas", Theme::bg()), ("panel", Theme::panel_bg())] {
                    let r = cr(fg, blend(tint, bg));
                    assert!(r >= 4.5, "{what}-on-own-tint/{surface} dark={dark}: {r:.2}");
                }
            }
            for preset in [AccentPreset::Violet, AccentPreset::Blue, AccentPreset::Emerald, AccentPreset::Amber, AccentPreset::Rose] {
                Theme::set_accent_preset(preset);
                let r = cr(Theme::on_accent(), Theme::accent());
                assert!(r >= 4.5, "on_accent/{preset:?} dark={dark}: {r:.2}");
            }
        }
        Theme::set_dark(true);
        Theme::set_accent_preset(AccentPreset::Violet);
    }

    #[test]
    fn parses_windows_light_theme_value() {
        let reg_out = "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\n    AppsUseLightTheme    REG_DWORD    0x1\n";
        assert_eq!(Theme::parse_light_theme_value(reg_out), Some(false));
        assert_eq!(Theme::parse_light_theme_value(reg_out.replace("0x1", "0x0").as_str()), Some(true));
        assert_eq!(Theme::parse_light_theme_value("garbage"), None);
    }
}

/// Layered design tokens for dark and light modes.
/// Presentation-only; domain and application layers never depend on Theme.
pub struct Theme;

impl Theme {
    pub fn set_dark(dark: bool) {
        *DARK.write().unwrap_or_else(|e| e.into_inner()) = dark;
    }

    pub fn set_reduce_motion(reduce: bool) {
        *REDUCE_MOTION.write().unwrap_or_else(|e| e.into_inner()) = reduce;
    }

    pub fn reduce_motion() -> bool {
        *REDUCE_MOTION.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_dark() -> bool {
        *DARK.read().unwrap_or_else(|e| e.into_inner())
    }

    fn pick(dark: u32, light: u32) -> u32 {
        if Self::is_dark() { dark } else { light }
    }

    /// Deep app canvas background.
    pub fn bg() -> u32 {
        Self::pick(0x0b0c10, 0xf3f5f9)
    }

    /// Sidebar & titlebar chrome surface.
    pub fn sidebar_bg() -> u32 {
        Self::pick(0x12141c, 0xe8ebf2)
    }

    /// Primary elevated card / panel surface.
    pub fn panel_bg() -> u32 {
        Self::pick(0x191b26, 0xffffff)
    }

    /// Interactive control fill (unselected buttons, segmented options, chips).
    pub fn control_bg() -> u32 {
        Self::pick(0x222534, 0xedf0f6)
    }

    /// Recessed input surface so inputs are clearly distinct from cards and buttons.
    pub fn input_bg() -> u32 {
        Self::pick(0x101219, 0xf8f9fc)
    }

    /// Subtle hover fill for neutral surfaces.
    pub fn hover_bg() -> u32 {
        Self::pick(0x2b2f42, 0xe2e6f0)
    }

    /// Subtle structural border for cards and dividers.
    pub fn border() -> u32 {
        Self::pick(0x2a2d3e, 0xdbe0ea)
    }

    /// Higher-contrast border for inputs and interactive buttons.
    pub fn border_strong() -> u32 {
        Self::pick(0x3a3f56, 0xc3cbd9)
    }

    pub fn set_accent_preset(preset: AccentPreset) {
        *ACCENT_PRESET.write().unwrap_or_else(|e| e.into_inner()) = preset;
    }

    pub fn accent_preset() -> AccentPreset {
        *ACCENT_PRESET.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_follow_system_accent(follow: bool) {
        if follow {
            Self::set_accent_preset(AccentPreset::System);
        } else if Self::accent_preset() == AccentPreset::System {
            Self::set_accent_preset(AccentPreset::Violet);
        }
    }

    /// Override the accent (e.g. from the Windows system accent color).
    pub fn set_system_accent(color: Option<u32>) {
        *ACCENT_OVERRIDE.write().unwrap_or_else(|e| e.into_inner()) = color;
    }

    /// Read the Windows accent color from the registry (best-effort).
    /// Windows DWM stores `AccentColor` as `0xAABBGGRR`, so swap R and B.
    #[cfg(windows)]
    pub fn detect_system_accent() -> Option<u32> {
        let mut cmd = std::process::Command::new("reg");
        cmd.args([
            "query",
            r"HKCU\Software\Microsoft\Windows\DWM",
            "/v",
            "AccentColor",
        ]);
        // CREATE_NO_WINDOW: reg.exe is a console app; keep its console hidden.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let out = cmd.output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for tok in text.split_whitespace() {
            if tok.len() == 10 && tok.starts_with("0x") {
                if let Ok(v) = u32::from_str_radix(&tok[2..], 16) {
                    let r = v & 0xff;
                    let g = (v >> 8) & 0xff;
                    let b = (v >> 16) & 0xff;
                    return Some((r << 16) | (g << 8) | b);
                }
            }
        }
        None
    }

    /// Windows light/dark mode from `AppsUseLightTheme` (1 = light).
    /// `Some(true)` means dark mode is preferred. Pure parse for tests.
    pub fn parse_light_theme_value(text: &str) -> Option<bool> {
        let tok = text.split_whitespace().last()?;
        let v: i64 = match tok.strip_prefix("0x") {
            Some(hex) => i64::from_str_radix(hex, 16).ok()?,
            None => tok.parse().ok()?,
        };
        Some(v == 0)
    }

    /// Best-effort current Windows theme: `Some(true)` = dark preferred.
    #[cfg(windows)]
    pub fn detect_system_dark() -> Option<bool> {
        let mut cmd = std::process::Command::new("reg");
        cmd.args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "/v",
            "AppsUseLightTheme",
        ]);
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
        let out = cmd.output().ok()?;
        Self::parse_light_theme_value(&String::from_utf8_lossy(&out.stdout))
    }

    #[cfg(not(windows))]
    pub fn detect_system_dark() -> Option<bool> {
        None
    }

    pub fn accent() -> u32 {
        match Self::accent_preset() {
            AccentPreset::Violet => Self::pick(0x7c5cff, 0x6344f5),
            AccentPreset::Blue => Self::pick(0x3b82f6, 0x2563eb),
            AccentPreset::Emerald => Self::pick(0x10b981, 0x059669),
            AccentPreset::Amber => Self::pick(0xf59e0b, 0xd97706),
            AccentPreset::Rose => Self::pick(0xf43f5e, 0xe11d48),
            AccentPreset::System => ACCENT_OVERRIDE
                .read()
                .unwrap()
                .unwrap_or_else(|| Self::pick(0x7c5cff, 0x6344f5)),
        }
    }

    /// Asset path of the logo recolored to the current accent (see
    /// `themed_logo_svg` in main.rs). Changes with the accent preset and
    /// with dark/light, so the logo always matches the UI.
    pub fn logo_path() -> String {
        format!("logo-{:06x}.svg", Self::accent())
    }

    pub fn accent_hover() -> u32 {
        let base = Self::accent();
        if Self::is_dark() {
            Self::shift(base, 14)
        } else {
            Self::shift(base, -12)
        }
    }

    fn shift(color: u32, delta: i32) -> u32 {
        let ch = |shift: u32| -> u32 {
            let v = ((color >> shift) & 0xff) as i32 + delta;
            v.clamp(0, 255) as u32
        };
        (ch(16) << 16) | (ch(8) << 8) | ch(0)
    }

    /// Apply an alpha byte (`0x00..=0xff`) to a `0xRRGGBB` color for `rgba()`.
    pub fn with_alpha(color: u32, alpha: u8) -> u32 {
        (color << 8) | (alpha as u32)
    }

    /// Accent color at ~12% alpha for selected tiles and icon badges.
    pub fn accent_tint() -> u32 {
        Self::with_alpha(Self::accent(), 0x1f)
    }

    /// Accent color at ~5% alpha for subtle large-area tints (drop zones).
    pub fn accent_tint_soft() -> u32 {
        Self::with_alpha(Self::accent(), 0x0d)
    }

    pub fn success() -> u32 {
        // Light values darkened for WCAG AA text contrast on the panel
        // AND on their own tint banners over the canvas (see contrast
        // test); dark values already pass.
        Self::pick(0x30c46c, 0x0c6b4b)
    }
    pub fn warning() -> u32 {
        Self::pick(0xf5b83d, 0xa34907)
    }
    pub fn error() -> u32 {
        Self::pick(0xf05258, 0xbe2129)
    }
    pub fn info() -> u32 {
        Self::pick(0x38bdf8, 0x0369a1)
    }

    pub fn success_tint() -> u32 {
        Self::with_alpha(Self::success(), Self::pick_alpha(0x17, 0x12))
    }
    pub fn warning_tint() -> u32 {
        Self::with_alpha(Self::warning(), Self::pick_alpha(0x19, 0x14))
    }
    pub fn error_tint() -> u32 {
        // Dark alpha capped so error text on its own tint over the panel
        // stays >=4.5:1 (bare dark error/panel is only ~4.9).
        Self::with_alpha(Self::error(), Self::pick_alpha(0x12, 0x12))
    }
    pub fn info_tint() -> u32 {
        Self::with_alpha(Self::info(), Self::pick_alpha(0x15, 0x11))
    }

    fn pick_alpha(dark: u8, light: u8) -> u8 {
        if Self::is_dark() { dark } else { light }
    }

    pub fn text() -> u32 {
        Self::pick(0xf3f4f9, 0x14161f)
    }
    pub fn text_muted() -> u32 {
        Self::pick(0x9ca1b6, 0x596075)
    }
    pub fn text_dim() -> u32 {
        // Calibrated for WCAG AA (>=4.5) on panel/control in both modes
        // (see contrast test below); keep dimmer than text_muted.
        Self::pick(0x8b92a8, 0x626a7f)
    }

    /// Modal scrim over the workspace (black at ~45% alpha) — see DESIGN.md Elevation.
    pub const SCRIM: u32 = 0x00000073;

    /// Fully transparent fill/border (unselected segmented option, nav item).
    pub const TRANSPARENT: u32 = 0x00000000;

    /// Standard field widths: short numeric, standard (passwords/ranges), wide (names/paths).
    pub const FIELD_SHORT: f32 = 180.0;
    pub const FIELD_STD: f32 = 340.0;
    pub const FIELD_WIDE: f32 = 420.0;

    /// Foreground that stays readable on `accent()` (white or black,
    /// whichever contrasts more; the better of the two is always >= 4.5:1).
    pub fn on_accent() -> u32 {
        fn lum(hex: u32) -> f64 {
            let f = |shift: u32| -> f64 {
                let c = ((hex >> shift) & 0xff) as f64 / 255.0;
                if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
        }
        let bg = lum(Self::accent());
        let white = 1.05 / (bg + 0.05);
        let dark = (bg + 0.05) / 0.05;
        if white >= dark { 0xffffff } else { 0x000000 }
    }

    pub fn app_bg() -> gpui_kit::Div {
        // Keep a subtle tinted canvas in dark mode for consistent card contrast
        // while still letting Windows 11 Mica softly breathe underneath.
        if Self::is_dark() {
            div().bg(rgba(Self::with_alpha(Self::bg(), 0xe8))).size_full()
        } else {
            div().bg(rgb(Self::bg())).size_full()
        }
    }

    /// Standard bordered content card used across tool views. Flat: tone
    /// and the 1px border carry structure (see DESIGN.md Tonal-First Rule).
    pub fn panel() -> gpui_kit::Div {
        div()
            .p_5()
            .rounded_lg()
            .bg(rgb(Self::panel_bg()))
            .border_1()
            .border_color(rgb(Self::border()))
    }
}
