use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Context, FontWeight, MouseButton, Render, Window};

use crate::application::{EngineHandle, PdfEngine};
use crate::infrastructure::config::{load as load_settings, save as save_settings, Settings};
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::button::{
    button_with_icon, segmented_group, segmented_option, toggle_switch,
};
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::ui::{field_label, kv_row, rtl_row, section_card};
use crate::presentation::i18n;
use crate::presentation::theme::{AccentPreset, Theme};

/// Settings tool: QPDF executable, dark/light theme, accent preset, and shortcuts.
pub struct SettingsView {
    handle: EngineHandle,
    chosen: Option<PathBuf>,
    theme_mode: String,
    open_output: bool,
    reduce_motion: bool,
    message: Option<(String, bool)>,
}

impl SettingsView {
    pub fn new(handle: EngineHandle) -> Self {
        let saved = load_settings();
        Self {
            handle,
            chosen: saved.qpdf_path,
            theme_mode: saved.theme.unwrap_or_else(|| "dark".to_string()),
            open_output: saved.open_output_after,
            reduce_motion: saved.reduce_motion,
            message: None,
        }
    }

    fn prefs(&self) -> Settings {
        // Load-modify-save so recent files/history survive a settings change.
        let preset = Theme::accent_preset();
        let mut s = load_settings();
        s.qpdf_path = self.chosen.clone();
        s.lang = Some("en".into());
        s.theme = Some(self.theme_mode.clone());
        s.open_output_after = self.open_output;
        s.reduce_motion = self.reduce_motion;
        s.accent_system = Some(preset == AccentPreset::System);
        s.accent_preset = Some(preset.key().into());
        s
    }

    fn apply_accent(&mut self, preset: AccentPreset) {
        Theme::set_accent_preset(preset);
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some((i18n::tr("Preferences saved.", "تم حفظ التفضيلات."), true)),
            Err(e) => {
                self.message = Some((
                    i18n::shape_if_ar(&format!(
                        "{}: {e}",
                        i18n::tr("Could not save settings", "تعذر حفظ الإعدادات")
                    )),
                    false,
                ))
            }
        }
    }

    fn apply_reduce_motion(&mut self, value: bool) {
        self.reduce_motion = value;
        Theme::set_reduce_motion(value);
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some((i18n::tr("Preferences saved.", "تم حفظ التفضيلات."), true)),
            Err(e) => {
                self.message = Some((
                    i18n::shape_if_ar(&format!(
                        "{}: {e}",
                        i18n::tr("Could not save settings", "تعذر حفظ الإعدادات")
                    )),
                    false,
                ))
            }
        }
    }

    fn apply_open_output(&mut self, value: bool) {
        self.open_output = value;
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some((i18n::tr("Preferences saved.", "تم حفظ التفضيلات."), true)),
            Err(e) => {
                self.message = Some((
                    i18n::shape_if_ar(&format!(
                        "{}: {e}",
                        i18n::tr("Could not save settings", "تعذر حفظ الإعدادات")
                    )),
                    false,
                ))
            }
        }
    }

    fn apply_theme_mode(&mut self, mode: &str) {
        self.theme_mode = mode.to_string();
        let dark = match mode {
            "light" => false,
            "system" => Theme::detect_system_dark().unwrap_or(true),
            _ => true,
        };
        Theme::set_dark(dark);
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some((i18n::tr("Preferences saved.", "تم حفظ التفضيلات."), true)),
            Err(e) => {
                self.message = Some((
                    i18n::shape_if_ar(&format!(
                        "{}: {e}",
                        i18n::tr("Could not save settings", "تعذر حفظ الإعدادات")
                    )),
                    false,
                ))
            }
        }
    }

    fn apply(&mut self, chosen: Option<PathBuf>) {
        self.chosen = chosen.clone();
        let settings = self.prefs();
        if let Err(e) = save_settings(&settings) {
            self.message = Some((
                i18n::shape_if_ar(&format!(
                    "{}: {e}",
                    i18n::tr("Could not save settings", "تعذر حفظ الإعدادات")
                )),
                false,
            ));
            return;
        }
        let engine = QpdfEngine::new(chosen.as_deref(), Arc::new(StdRunner))
            .ok()
            .map(|e| Arc::new(e) as Arc<dyn PdfEngine>);
        let ok = engine.is_some();
        *self.handle.lock().unwrap() = engine;
        self.message = Some(if ok {
            (
                i18n::tr("Saved — QPDF engine updated.", "تم الحفظ — تم تحديث محرك QPDF."),
                true,
            )
        } else {
            (
                i18n::tr(
                    "Saved, but QPDF could not be started from that path. Check the path or reset to auto-detect.",
                    "تم الحفظ، لكن تعذر تشغيل QPDF من هذا المسار. تحقق منه أو أعد الضبط للكشف التلقائي.",
                ),
                false,
            )
        });
    }

    fn preset_label(preset: AccentPreset) -> String {
        match preset {
            AccentPreset::Violet => i18n::tr("Violet", "بنفسجي"),
            AccentPreset::Blue => i18n::tr("Blue", "أزرق"),
            AccentPreset::Emerald => i18n::tr("Emerald", "زمردي"),
            AccentPreset::Amber => i18n::tr("Amber", "عنبري"),
            AccentPreset::Rose => i18n::tr("Rose", "وردي"),
            AccentPreset::System => i18n::tr("Windows", "ويندوز"),
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let status = {
            let guard = self.handle.lock().unwrap();
            guard
                .as_ref()
                .map(|e| (e.executable().to_path_buf(), e.version()))
        };

        let mut status_panel = section_card(i18n::tr("QPDF Engine", "محرك QPDF"));
        status_panel = match &status {
            Some((exe, v)) => status_panel
                .child(kv_row(
                    i18n::tr("Status", "الحالة"),
                    i18n::tr("Ready", "جاهز"),
                ))
                .child(kv_row(
                    i18n::tr("Version", "الإصدار"),
                    format!("{}.{}.{}", v.0, v.1, v.2),
                ))
                .child(kv_row(
                    i18n::tr("Executable", "الملف التنفيذي"),
                    exe.display().to_string(),
                )),
            None => status_panel.child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgba(Theme::error_tint()))
                    .border_1()
                    .border_color(rgba(Theme::with_alpha(Theme::error(), 0x66)))
                    .text_sm()
                    .text_color(rgb(Theme::error()))
                    .child(i18n::tr(
                        "QPDF was not found. Install it (Windows: winget install qpdf; Linux: apt install qpdf) or choose its executable below.",
                        "لم يتم العثور على QPDF. قم بتثبيته (Windows: winget install qpdf؛ Linux: apt install qpdf) أو اختر ملفه التنفيذي أدناه.",
                    )),
            ),
        };

        let active_preset = Theme::accent_preset();
        let mut swatch_row = rtl_row().gap_2().items_center().flex_wrap();
        for preset in AccentPreset::ALL {
            let e = entity.clone();
            let selected = preset == active_preset;
            let color = preset.swatch();
            swatch_row = swatch_row.child(
                div()
                    .id(format!("accent-{}", preset.key()))
                    .px_3()
                    .py_1p5()
                    .rounded_full()
                    .cursor_pointer()
                    .flex()
                    .when(i18n::is_ar(), |d| d.flex_row_reverse())
                    .when(!i18n::is_ar(), |d| d.flex_row())
                    .items_center()
                    .gap_2()
                    .bg(if selected {
                        rgba(Theme::with_alpha(color, 0x26))
                    } else {
                        rgb(Theme::control_bg())
                    })
                    .border_1()
                    .border_color(if selected {
                        rgb(color)
                    } else {
                        rgb(Theme::border_strong())
                    })
                    .text_xs()
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if selected {
                        Theme::text()
                    } else {
                        Theme::text_muted()
                    }))
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        e.update(cx, |v, cx| {
                            v.apply_accent(preset);
                            cx.notify();
                        });
                    })
                    .child(div().w(px(10.0)).h(px(10.0)).rounded_full().bg(rgb(color)))
                    .child(Self::preset_label(preset)),
            );
        }

        let appearance_card = section_card(i18n::tr("Appearance", "المظهر"))
            .child(
                rtl_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        rtl_row()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(if Theme::is_dark() { IconName::Moon } else { IconName::Sun })
                                    .size(px(15.0))
                                    .text_color(rgb(Theme::text_muted())),
                            )
                            .child(field_label(i18n::tr("Theme", "المظهر"))),
                    )
                    .child(
                        segmented_group()
                            .child(segmented_option("theme-dark", i18n::tr("Dark", "داكن"), self.theme_mode == "dark", {
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    entity.update(cx, |v, cx| {
                                        v.apply_theme_mode("dark");
                                        cx.notify();
                                    })
                                }
                            }))
                            .child(segmented_option("theme-light", i18n::tr("Light", "فاتح"), self.theme_mode == "light", {
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    entity.update(cx, |v, cx| {
                                        v.apply_theme_mode("light");
                                        cx.notify();
                                    })
                                }
                            }))
                            .child(segmented_option("theme-system", i18n::tr("System", "النظام"), self.theme_mode == "system", {
                                let entity = entity.clone();
                                move |_, _, cx| {
                                    entity.update(cx, |v, cx| {
                                        v.apply_theme_mode("system");
                                        cx.notify();
                                    })
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .pt_1()
                    .child(
                        rtl_row()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(IconName::Palette).size(px(15.0)).text_color(rgb(Theme::text_muted())))
                            .child(field_label(i18n::tr("Accent color", "لون التمييز"))),
                    )
                    .child(swatch_row),
            );

        let path_card = section_card(i18n::tr("QPDF Executable Path", "مسار برنامج QPDF"))
            .child(file_row(
                i18n::tr("Custom executable (blank = auto-detect)", "ملف تنفيذي مخصص (فارغ = كشف تلقائي)"),
                self.chosen.as_ref(),
                i18n::tr("Auto-detect from PATH", "كشف تلقائي من PATH"),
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
                rtl_row()
                    .gap_3()
                    .items_center()
                    .child(button_with_icon(
                        "settings-save",
                        Icon::new(IconName::Check),
                        i18n::tr("Save & Apply", "حفظ وتطبيق"),
                        true,
                        {
                            let entity = entity.clone();
                            move |_, _, cx| {
                                let chosen = entity.read(cx).chosen.clone();
                                entity.update(cx, |v, cx| {
                                    v.apply(chosen);
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(button_with_icon(
                        "settings-reset",
                        Icon::new(IconName::RotateCcw),
                        i18n::tr("Reset to Auto-detect", "إعادة للكشف التلقائي"),
                        false,
                        {
                            let entity = entity.clone();
                            move |_, _, cx| {
                                entity.update(cx, |v, cx| {
                                    v.apply(None);
                                    cx.notify();
                                });
                            }
                        },
                    )),
            );

        let shortcuts_card = section_card(i18n::tr("Keyboard Shortcuts", "اختصارات لوحة المفاتيح"))
            .child(kv_row(i18n::tr("Search tools", "البحث في الأدوات"), "Ctrl+K"))
            .child(kv_row(i18n::tr("Jump to tool", "الانتقال لأداة"), "Ctrl+1 … Ctrl+9"))
            .child(kv_row(i18n::tr("Next / previous tool", "الأداة التالية / السابقة"), "Ctrl+Tab / Ctrl+Shift+Tab"))
            .child(kv_row(i18n::tr("Move between fields", "التنقل بين الحقول"), "Tab / Shift+Tab"))
            .child(kv_row(i18n::tr("Close search palette", "إغلاق نافذة البحث"), "Esc"));

        let behavior_card = section_card(i18n::tr("Behavior", "السلوك"))
            .child(toggle_switch(
                "set-open-output",
                i18n::tr("Open output file after a successful operation", "فتح ملف المخرج بعد نجاح العملية"),
                self.open_output,
                {
                    let entity = entity.clone();
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            let next = !v.open_output;
                            v.apply_open_output(next);
                            cx.notify();
                        })
                    }
                },
            ))
            .child(toggle_switch(
                "set-reduce-motion",
                i18n::tr("Reduce motion (disable page animation)", "تقليل الحركة (تعطيل حركة الصفحات)"),
                self.reduce_motion,
                {
                    let entity = entity.clone();
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            let next = !v.reduce_motion;
                            v.apply_reduce_motion(next);
                            cx.notify();
                        })
                    }
                },
            ));

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(status_panel)
            .child(appearance_card)
            .child(behavior_card)
            .child(path_card)
            .child(shortcuts_card);

        if let Some((msg, ok)) = &self.message {
            let color = if *ok { Theme::success() } else { Theme::error() };
            let bg = if *ok { Theme::success_tint() } else { Theme::error_tint() };
            root = root.child(
                div()
                    .px_4()
                    .py_2p5()
                    .rounded_md()
                    .bg(rgba(bg))
                    .border_1()
                    .border_color(rgba(Theme::with_alpha(color, 0x66)))
                    .text_sm()
                    .text_color(rgb(color))
                    .child(msg.clone()),
            );
        }
        root
    }
}
