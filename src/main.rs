mod application;
mod domain;
mod infrastructure;
mod presentation;

use gpui_kit::{prelude::*, px, size, App, Bounds, KeyBinding, TaskExt, WindowBounds, WindowOptions};

use presentation::components::text_input::{Backspace, Delete, End, Home, Left, Paste, Right};
use presentation::shell::{
    ClosePalette, NextTool, PaletteEnter, PrevTool, TogglePalette, Tool1, Tool2, Tool3, Tool4,
    Tool5, Tool6, Tool7, Tool8, Tool9,
};
use presentation::ShellView;
use tracing::info;

fn main() {
    infrastructure::logging::init();
    info!("gpdf-studio starting");
    match infrastructure::qpdf::locate::locate(None) {
        Ok(exe) => {
            let runner = infrastructure::qpdf::StdRunner;
            match infrastructure::qpdf::locate::detect_version(&exe, &runner) {
                Ok(v) => info!("qpdf {}.{}.{} found at {}", v.0, v.1, v.2, exe.display()),
                Err(e) => tracing::warn!("qpdf version check failed: {e}"),
            }
        }
        Err(e) => tracing::warn!("qpdf not available yet: {e}"),
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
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
        ]);
        let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
        if let Err(e) = cx.open_window(
            WindowOptions {
                window_background: gpui_kit::WindowBackgroundAppearance::MicaBackdrop,
                titlebar: None,
                window_min_size: Some(size(px(680.0), px(480.0))),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(ShellView::new),
        ) {
            tracing::error!("failed to open window: {e}");
            cx.quit();
            return;
        }
        cx.activate(true);
    });
}
