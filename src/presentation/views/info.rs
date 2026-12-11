use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, MouseButton, Render, Task, Window};

use crate::application::{get_info_with_password, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::info::PdfInfo;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::components::button::{button, button_with_icon};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(PdfInfo),
    Failed { message: String, details: Option<String> },
}

/// PDF Information tool: pick a file, inspect it (async via background executor).
pub struct InfoView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    password_input: Entity<TextInput>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl InfoView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Only needed for encrypted PDFs", "مطلوب فقط للملفات المشفرة", true)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        self.picked = Some(path);
        self.status = Status::Idle;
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

    fn format_size(bytes: u64) -> String {
        if bytes < 1024 {
            format!("{bytes} B")
        } else if bytes < 1024 * 1024 {
            format!("{:.1} KB", bytes as f64 / 1024.0)
        } else {
            format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
        }
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("Choose a PDF file, then click Inspect.", "اختر ملف PDF ثم اضغط فحص.")),
            ),
            Status::Running => panel.child(
                div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Inspecting…", "جارٍ الفحص…")),
            ),
            Status::Done(info) => {
                let yn = |b: Option<bool>| match b {
                    Some(true) => crate::presentation::i18n::tr("Yes", "نعم"),
                    Some(false) => crate::presentation::i18n::tr("No", "لا"),
                    None => crate::presentation::i18n::tr("Unknown", "غير معروف"),
                };
                panel = panel
                    .child(Self::row(&crate::presentation::i18n::tr("Pages", "الصفحات"), info.page_count.map(|n| n.to_string()).unwrap_or_else(|| "—".into())))
                    .child(Self::row(&crate::presentation::i18n::tr("PDF version", "إصدار PDF"), info.pdf_version.clone().unwrap_or_else(|| "—".into())))
                    .child(Self::row(&crate::presentation::i18n::tr("Encrypted", "مشفر"), if info.encrypted { crate::presentation::i18n::tr("Yes", "نعم") } else { crate::presentation::i18n::tr("No", "لا") }.into()))
                    .when(info.capabilities.is_some(), |p| p.child(Self::row(&crate::presentation::i18n::tr("Permissions", "الأذونات"), info.capabilities.clone().unwrap())))
                    .child(Self::row(&crate::presentation::i18n::tr("Linearized", "مُهيأ للويب"), yn(info.linearized).into()))
                    .child(Self::row(&crate::presentation::i18n::tr("File size", "حجم الملف"), info.file_size.map(Self::format_size).unwrap_or_else(|| "—".into())));
                if info.encrypted && info.page_count.is_none() {
                    panel = panel.child(
                        div().mt_2().text_color(rgb(Theme::text_muted()))
                            .child(crate::presentation::i18n::tr("This file is password-protected; enter its password above and inspect again.", "هذا الملف محمي بكلمة مرور؛ اكتبها بالأعلى وافحص مرة أخرى.")),
                    );
                }
                panel
            }
            Status::Failed { message, details } => {
                panel = panel.child(div().text_color(rgb(0xe5484d)).child(message.clone()));
                if let Some(d) = details {
                    let entity = cx.entity();
                    let show = self.show_details;
                    panel = panel
                        .child(
                            div().mt_2().id("info-details-toggle").cursor_pointer()
                                .text_color(rgb(Theme::accent()))
                                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                                    entity.update(cx, |v, cx| {
                                        v.show_details = !show;
                                        cx.notify();
                                    });
                                })
                                .child(if show { crate::presentation::i18n::tr("Hide details", "إخفاء التفاصيل") } else { crate::presentation::i18n::tr("Show details", "إظهار التفاصيل") }),
                        )
                        .when(show, |p| p.child(div().mt_2().text_sm().text_color(rgb(Theme::text_muted())).child(d.clone())));
                }
                panel
            }
        };
        panel
    }
}

impl Render for InfoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let password_input = self.password_input.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-info", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
                    let e = browse_entity.clone();
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            e.update(cx, |v, cx| { v.set_picked(p); cx.notify(); });
                        }
                    }
                }))
            })
            .when(self.picked.is_some(), |c| c.child(file_row(
                &crate::presentation::i18n::tr("PDF file", "ملف PDF"),
                self.picked.as_ref(),
                crate::presentation::i18n::tr("No file selected", "لم يتم اختيار ملف"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        browse_entity.update(cx, |v, cx| {
                            v.picked = Some(p);
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    }
                },
            )))
            .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("Password (only if the PDF is encrypted)", "كلمة المرور (إذا كان PDF مشفرًا)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(password_input.clone()))
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "inspect",
                        Icon::new(IconName::Info),
                        if running { crate::presentation::i18n::tr("Inspecting…", "جارٍ الفحص…") } else { crate::presentation::i18n::tr("Inspect PDF", "فحص PDF") },
                        true,
                        move |_, _, cx| {
                            let password = password_input.read(cx).content().to_string();
                            let Some(path) = picked.clone() else {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed {
                                        message: crate::presentation::i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا.").into(),
                                        details: None,
                                    };
                                    cx.notify();
                                });
                                return;
                            };
                            let Some(engine) = engine.clone() else {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed {
                                        message: AppError::QpdfNotFound.user_message(),
                                        details: AppError::QpdfNotFound.details().map(str::to_owned),
                                    };
                                    cx.notify();
                                });
                                return;
                            };
                            let work = cx.background_executor().spawn(async move {
                                get_info_with_password(engine.as_ref(), &path, Some(&password))
                            });
                            let entity2 = entity.clone();
                            entity.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        entity2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(info) => Status::Done(info),
                                                Err(e) => Status::Failed {
                                                    message: e.user_message(),
                                                    details: e.details().map(str::to_owned),
                                                },
                                            };
                                            match &v.status { Status::Done(_) => crate::presentation::shell::toast(crate::presentation::i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
                                            v.task = None;
                                            cx.notify();
                                        });
                                    });
                                }));
                                cx.notify();
                            });
                        },
                    ),
                ),
            )
            .child(self.status_panel(cx))
    }
}
