use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{div, prelude::*, px, rgb, Context, Render, Window};

use crate::application::{EngineHandle, PdfEngine};
use crate::infrastructure::config::{load as load_settings, save as save_settings, Settings};
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::button::button;
use crate::presentation::components::file_row::file_row;
use crate::presentation::i18n::{self, Lang};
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

    fn prefs(&self) -> Settings {
        Settings {
            qpdf_path: self.chosen.clone(),
            lang: Some(if i18n::lang() == Lang::Ar { "ar" } else { "en" }.into()),
            theme: Some(if Theme::is_dark() { "dark" } else { "light" }.into()),
            accent_system: Some(Theme::follows_system_accent()),
        }
    }

    fn apply_accent(&mut self, follow: bool) {
        Theme::set_follow_system_accent(follow);
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some(i18n::tr("Saved.", "تم الحفظ.").into()),
            Err(e) => self.message = Some(format!("Could not save settings: {e}")),
        }
    }

    fn apply_prefs(&mut self, lang: Lang, dark: bool) {
        i18n::set_lang(lang);
        Theme::set_dark(dark);
        match save_settings(&self.prefs()) {
            Ok(()) => self.message = Some(i18n::tr("Saved.", "تم الحفظ.").into()),
            Err(e) => self.message = Some(format!("Could not save settings: {e}")),
        }
    }

    fn apply(&mut self, chosen: Option<PathBuf>) {
        self.chosen = chosen.clone();
        let settings = self.prefs();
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

    fn label(text: &str) -> gpui_kit::Div {
        div().text_sm().text_color(rgb(Theme::text_muted())).child(text.to_string())
    }

    fn row(label: &str, value: String) -> gpui_kit::Div {
        let mut row = div().flex();
        row = if crate::presentation::i18n::is_ar() {
            row.flex_row_reverse()
        } else {
            row.flex_row()
        };
        row.gap_3()
            .py_1()
            .child(div().w(px(160.0)).text_color(rgb(Theme::text_muted())).child(label.to_string()))
            .child(div().text_color(rgb(Theme::text())).child(value))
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

        let mut status_panel = Theme::panel();
        status_panel = match &status {
            Some((exe, v)) => status_panel
                .child(Self::row(&i18n::tr("Status", "الحالة"), i18n::tr("QPDF found", "تم العثور على QPDF").into()))
                .child(Self::row(&i18n::tr("Executable", "الملف التنفيذي"), exe.display().to_string()))
                .child(Self::row(&i18n::tr("Version", "الإصدار"), format!("{}.{}.{}", v.0, v.1, v.2))),
            None => status_panel.child(
                div().text_color(rgb(0xe5484d))
                    .child(i18n::tr(
                        "QPDF was not found. Install it (Windows: winget install qpdf; Linux: apt install qpdf) or choose its executable below.",
                        "لم يتم العثور على QPDF. قم بتثبيته (Windows: winget install qpdf؛ Linux: apt install qpdf) أو اختر ملفه التنفيذي أدناه.",
                    )),
            ),
        };

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            
            .child(status_panel)
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(Self::label(&i18n::tr("Language", "اللغة")))
                    .child(button("lang-en", "English", i18n::lang() == Lang::En, {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_prefs(Lang::En, Theme::is_dark()); cx.notify(); })
                    }))
                    .child(button("lang-ar", i18n::tr("Arabic", "العربية"), i18n::lang() == Lang::Ar, {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_prefs(Lang::Ar, Theme::is_dark()); cx.notify(); })
                    })),
            )
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(Self::label(&i18n::tr("Theme", "المظهر")))
                    .child(button("theme-dark", i18n::tr("Dark", "داكن"), Theme::is_dark(), {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_prefs(i18n::lang(), true); cx.notify(); })
                    }))
                    .child(button("theme-light", i18n::tr("Light", "فاتح"), !Theme::is_dark(), {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_prefs(i18n::lang(), false); cx.notify(); })
                    })),
            )
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(Self::label(&i18n::tr("Accent", "لون التمييز")))
                    .child(button("accent-brand", i18n::tr("Brand violet", "بنفسجي العلامة"), !Theme::follows_system_accent(), {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_accent(false); cx.notify(); })
                    }))
                    .child(button("accent-system", i18n::tr("Windows accent", "لون ويندوز"), Theme::follows_system_accent(), {
                        let entity = entity.clone();
                        move |_, _, cx| entity.update(cx, |v, cx| { v.apply_accent(true); cx.notify(); })
                    })),
            )
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(i18n::tr("Keyboard shortcuts", "اختصارات لوحة المفاتيح")))
                    .child(Self::row(&i18n::tr("Search tools", "البحث في الأدوات"), "Ctrl+K".into()))
                    .child(Self::row(&i18n::tr("Go to tool", "الانتقال لأداة"), "Ctrl+1 … Ctrl+9".into()))
                    .child(Self::row(&i18n::tr("Next / previous tool", "الأداة التالية / السابقة"), "Ctrl+Tab / Ctrl+Shift+Tab".into()))
                    .child(Self::row(&i18n::tr("Close palette", "إغلاق البحث"), "Esc".into())),
            )
            .child(file_row(
                &i18n::tr("QPDF executable (blank = auto-detect)", "ملف QPDF التنفيذي (فارغ = كشف تلقائي)"),
                self.chosen.as_ref(),
                &i18n::tr("Auto-detect from PATH", "كشف تلقائي من PATH"),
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
                    .child(button("settings-save", i18n::tr("Save & Apply", "حفظ وتطبيق"), true, {
                        let entity = entity.clone();
                        move |_, _, cx| {
                            let chosen = entity.read(cx).chosen.clone();
                            entity.update(cx, |v, cx| {
                                v.apply(chosen);
                                cx.notify();
                            });
                        }
                    }))
                    .child(button("settings-reset", i18n::tr("Reset to Auto-detect", "إعادة تعيين للكشف التلقائي"), false, {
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
