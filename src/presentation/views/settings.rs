use std::path::PathBuf;
use std::sync::Arc;

use gpui::{div, prelude::*, px, rgb, Context, Render, Window};

use crate::application::{EngineHandle, PdfEngine};
use crate::infrastructure::config::{load as load_settings, save as save_settings, Settings};
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::button::button;
use crate::presentation::components::file_row::file_row;
use crate::presentation::theme::Theme;

/// Settings tool: QPDF executable (auto-detect or custom path), applied live.
pub struct SettingsView {
    handle: EngineHandle,
    chosen: Option<PathBuf>,
    message: Option<String>,
}

impl SettingsView {
    pub fn new(handle: EngineHandle) -> Self {
        Self {
            handle,
            chosen: load_settings().qpdf_path,
            message: None,
        }
    }

    fn apply(&mut self, chosen: Option<PathBuf>) {
        let settings = Settings { qpdf_path: chosen.clone() };
        if let Err(e) = save_settings(&settings) {
            self.message = Some(format!("Could not save settings: {e}"));
            return;
        }
        self.chosen = chosen.clone();
        let engine = QpdfEngine::new(chosen.as_deref(), Arc::new(StdRunner))
            .ok()
            .map(|e| Arc::new(e) as Arc<dyn PdfEngine>);
        let ok = engine.is_some();
        *self.handle.lock().unwrap() = engine;
        self.message = Some(if ok {
            "Saved — QPDF engine updated.".into()
        } else {
            "Saved, but QPDF could not be started from that path. Check the path or reset to auto-detect.".into()
        });
    }

    fn label(text: &str) -> gpui::Div {
        div().text_sm().text_color(rgb(Theme::TEXT_MUTED)).child(text.to_string())
    }

    fn row(label: &str, value: String) -> gpui::Div {
        div()
            .flex()
            .flex_row()
            .gap_3()
            .py_1()
            .child(div().w(px(160.0)).text_color(rgb(Theme::TEXT_MUTED)).child(label.to_string()))
            .child(div().text_color(rgb(Theme::TEXT)).child(value))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let status = {
            let guard = self.handle.lock().unwrap();
            guard.as_ref().map(|e| (e.executable().to_path_buf(), e.version()))
        };

        let mut status_panel = div()
            .p_5()
            .rounded_md()
            .bg(rgb(Theme::PANEL_BG))
            .border_1()
            .border_color(rgb(Theme::BORDER));
        status_panel = match &status {
            Some((exe, v)) => status_panel
                .child(Self::row("Status", "QPDF found".into()))
                .child(Self::row("Executable", exe.display().to_string()))
                .child(Self::row("Version", format!("{}.{}.{}", v.0, v.1, v.2))),
            None => status_panel.child(
                div().text_color(rgb(0xe5484d))
                    .child("QPDF was not found. Install it (Windows: winget install qpdf; Linux: apt install qpdf) or choose its executable below."),
            ),
        };

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .max_w(px(640.0))
            .child(status_panel)
            .child(file_row(
                "QPDF executable (blank = auto-detect)",
                self.chosen.as_ref(),
                "Auto-detect from PATH",
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        browse_entity.update(cx, |v, cx| {
                            v.chosen = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(button("settings-save", "Save & Apply", true, {
                        let entity = entity.clone();
                        move |_, _, cx| {
                            let chosen = entity.read(cx).chosen.clone();
                            entity.update(cx, |v, cx| {
                                v.apply(chosen);
                                cx.notify();
                            });
                        }
                    }))
                    .child(button("settings-reset", "Reset to Auto-detect", false, {
                        let entity = entity.clone();
                        move |_, _, cx| {
                            entity.update(cx, |v, cx| {
                                v.apply(None);
                                cx.notify();
                            });
                        }
                    })),
            );

        if let Some(msg) = &self.message {
            root = root.child(Self::label(msg));
        }
        root
    }
}
