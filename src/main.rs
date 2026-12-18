// Release builds are GUI-only: no console window next to the app (debug keeps
// the console so `cargo run` still shows logs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod infrastructure;
mod presentation;

use gpui_kit::{prelude::*, px, size, App, Bounds, KeyBinding, WindowBounds, WindowOptions};

use presentation::components::text_input::{
    Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll,
};
use presentation::shell::{
    ClosePalette, FocusNext, FocusPrev, NextTool, PaletteDown, PaletteEnter, PaletteUp,
    PrevTool, TogglePalette, Tool1, Tool2, Tool3, Tool4,
    Tool5, Tool6, Tool7, Tool8, Tool9,
};
use presentation::components::drop::pdf_paths_from_args;
use presentation::ShellView;
use tracing::info;

/// App assets: the GPUI Kit icon bundle plus our embedded logo.
struct AppAssets;

const LOGO_SVG: &str = include_str!("../assets/logo.svg");

/// Themed logo variant: `logo-<accent-hex>.svg` -> SVG with the frame
/// recolored to that accent. The hex in the path busts GPUI's image cache
/// whenever the user picks a different accent.
fn themed_logo_svg(path: &str) -> Option<String> {
    let hex = path.strip_prefix("logo-")?.strip_suffix(".svg")?;
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(LOGO_SVG.replace("#7955ff", &format!("#{hex}")))
    } else {
        None
    }
}

impl gpui_kit::AssetSource for AppAssets {
    fn load(
        &self,
        path: &str,
    ) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if path == "logo.svg" {
            return Ok(Some(std::borrow::Cow::Borrowed(include_bytes!(
                "../assets/logo.svg"
            ))));
        }
        if let Some(svg) = themed_logo_svg(path) {
            return Ok(Some(std::borrow::Cow::Owned(svg.into_bytes())));
        }
        // Absolute paths to rendered thumbnail files on disk.
        let p = std::path::Path::new(path);
        if p.is_absolute() && p.is_file() {
            if let Ok(bytes) = std::fs::read(p) {
                return Ok(Some(std::borrow::Cow::Owned(bytes)));
            }
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

/// Is a saved window rect reachable on some display? Requires a decent
/// overlap (>= 120x48 px) so a sliver of titlebar peeking from an edge —
/// or a window restored onto a since-removed monitor — counts as hidden.
/// Rects are `(left, top, right, bottom)`; no displays means visible
/// (never discard bounds on a headless/exotic setup).
fn window_on_display(x: f32, y: f32, w: f32, h: f32, displays: &[(f32, f32, f32, f32)]) -> bool {
    if displays.is_empty() {
        return true;
    }
    displays.iter().any(|&(l, t, r, b)| {
        let overlap_w = (x + w).min(r) - x.max(l);
        let overlap_h = (y + h).min(b) - y.max(t);
        overlap_w >= 120.0 && overlap_h >= 48.0
    })
}

fn main() {
    infrastructure::logging::init();
    info!("gpdf-studio starting");
    // No QPDF probe here: ShellView checks for it in the background after the
    // window is already painted (a synchronous probe only delayed startup).

    gpui_kit::application()
        .with_assets(AppAssets)
        .run(|cx: &mut App| {
        gpui_kit::init(cx);
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, None),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("ctrl-v", Paste, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("ctrl-a", SelectAll, None),
            KeyBinding::new("ctrl-c", Copy, None),
            KeyBinding::new("ctrl-x", Cut, None),
            KeyBinding::new("ctrl-1", Tool1, None),
            KeyBinding::new("ctrl-2", Tool2, None),
            KeyBinding::new("ctrl-3", Tool3, None),
            KeyBinding::new("ctrl-4", Tool4, None),
            KeyBinding::new("ctrl-5", Tool5, None),
            KeyBinding::new("ctrl-6", Tool6, None),
            KeyBinding::new("ctrl-7", Tool7, None),
            KeyBinding::new("ctrl-8", Tool8, None),
            KeyBinding::new("ctrl-9", Tool9, None),
            KeyBinding::new("ctrl-tab", NextTool, None),
            KeyBinding::new("ctrl-shift-tab", PrevTool, None),
            KeyBinding::new("ctrl-k", TogglePalette, None),
            KeyBinding::new("escape", ClosePalette, Some("Shell")),
            KeyBinding::new("enter", PaletteEnter, Some("Shell")),
            KeyBinding::new("up", PaletteUp, Some("Shell")),
            KeyBinding::new("down", PaletteDown, Some("Shell")),
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrev, None),
        ]);
        // PDFs passed on the command line (Open with / drag from Explorer):
        // shown through the Home drop picker on startup.
        let initial_files: Vec<std::path::PathBuf> =
            pdf_paths_from_args(&std::env::args_os().skip(1).collect::<Vec<_>>());
        // Saved bounds are only honored when the window would land on a
        // currently connected display (a removed monitor otherwise leaves
        // an invisible, unreachable window).
        let displays: Vec<(f32, f32, f32, f32)> = cx
            .displays()
            .iter()
            .map(|d| {
                let b = d.bounds();
                let l = f32::from(b.origin.x);
                let t = f32::from(b.origin.y);
                (l, t, l + f32::from(b.size.width), t + f32::from(b.size.height))
            })
            .collect();
        let saved_window = infrastructure::config::load().window.filter(|w| {
            w.width >= 680.0
                && w.height >= 480.0
                && window_on_display(w.x, w.y, w.width, w.height, &displays)
        });
        let bounds = match saved_window {
            Some(w) => Bounds {
                origin: gpui_kit::point(px(w.x), px(w.y)),
                size: size(px(w.width), px(w.height)),
            },
            None => Bounds::centered(None, size(px(1100.0), px(700.0)), cx),
        };
        if let Err(e) = cx.open_window(
            WindowOptions {
                window_background: gpui_kit::WindowBackgroundAppearance::MicaBackdrop,
                titlebar: None,
                window_min_size: Some(size(px(680.0), px(480.0))),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| ShellView::new_with_files(cx, initial_files.clone())),
        ) {
            tracing::error!("failed to open window: {e}");
            cx.quit();
            return;
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::{themed_logo_svg, window_on_display, AppAssets};

    #[test]
    fn app_assets_loads_absolute_thumbnail_path() {
        let dir = std::env::temp_dir().join("gpdf-asset-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("page-1.png");
        let png = [0x89u8, b'P', b'N', b'G', 13, 10, 26, 10, 42];
        std::fs::write(&file, png).unwrap();
        let assets = AppAssets;
        let loaded = gpui_kit::AssetSource::load(&assets, file.to_str().unwrap()).unwrap();
        assert_eq!(loaded.as_deref(), Some(&png[..]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn themed_logo_svg_recolors_only_the_frame() {
        let svg = themed_logo_svg("logo-3b82f6.svg").expect("valid themed logo path");
        assert!(svg.contains("#3b82f6"), "frame recolored to the accent");
        assert!(!svg.contains("#7955ff"), "template frame color is gone");
        assert!(svg.contains("#1b1b27"), "inset panel stays fixed");
        assert!(
            svg.contains(r#"viewBox="171 171 682 682""#),
            "viewBox cropped to the frame so the logo fills its box (no transparent margin)"
        );
        assert!(themed_logo_svg("logo-xyz.svg").is_none(), "bad hex rejected");
        assert!(themed_logo_svg("other.svg").is_none(), "non-logo paths ignored");
    }

    #[test]
    fn saved_window_must_land_on_a_connected_display() {
        // Primary 1920x1080 at origin; secondary to its left (negative x).
        let displays = [(0.0, 0.0, 1920.0, 1080.0), (-1280.0, 0.0, 0.0, 1024.0)];
        // Fully on the primary / on the left monitor: visible.
        assert!(window_on_display(100.0, 100.0, 1100.0, 700.0, &displays));
        assert!(window_on_display(-1200.0, 50.0, 1100.0, 700.0, &displays));
        // Straddling the bezel with plenty on both sides: visible.
        assert!(window_on_display(-200.0, 50.0, 1100.0, 700.0, &displays));
        // Restored onto a since-removed monitor to the right: hidden.
        assert!(!window_on_display(3000.0, 100.0, 1100.0, 700.0, &displays));
        // Only a sliver on screen (titlebar unreachable): hidden.
        assert!(!window_on_display(1850.0, 100.0, 1100.0, 700.0, &displays));
        assert!(!window_on_display(100.0, 1050.0, 1100.0, 700.0, &displays));
        // No display info (headless/exotic): keep the saved bounds.
        assert!(window_on_display(99999.0, 99999.0, 1100.0, 700.0, &[]));
    }
}
