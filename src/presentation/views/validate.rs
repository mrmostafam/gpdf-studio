use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, rgb, rgba, ClipboardItem, Context, FontWeight, Render, Task, Window};

use crate::application::{validate, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::validate::{ValidationReport, ValidationStatus};
use crate::presentation::components::button::{action_button, button_with_icon};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::picked_file_card;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, status_badge, status_error, status_idle, text_field,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(ValidationReport),
    Failed { message: String, details: Option<String> },
}

/// Validate PDF tool: pick a file, run `qpdf --check` (async), show verdict.
pub struct ValidateView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    password_input: gpui_kit::Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

const MAX_LINES: usize = 40;

impl ValidateView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            password_input: cx.new(|cx| {
                TextInput::new_localized(
                    cx,
                    "Password (only if the PDF is encrypted)",
                    "كلمة المرور (فقط لو الملف مشفر)",
                    true,
                )
            }),
            cancel: Arc::new(AtomicBool::new(false)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if matches!(self.status, Status::Running) {
            return;
        }
        crate::presentation::components::ui::record_recent(&path);
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        match &self.status {
            Status::Idle => status_idle(i18n::tr(
                "Choose a PDF file, then click Validate PDF.",
                "اختر ملف PDF ثم اضغط التحقق من PDF.",
            )),
            Status::Running => {
                let entity = cx.entity();
                crate::presentation::components::ui::status_running_cancel(
                    i18n::tr("Validating PDF structure…", "جارٍ التحقق من بنية PDF…"),
                    "validate-cancel",
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        });
                    },
                )
            }
            Status::Done(report) => {
                let (color, bg, icon) = match report.status {
                    ValidationStatus::Clean => (Theme::success(), Theme::success_tint(), IconName::CircleCheck),
                    ValidationStatus::Warnings => (Theme::warning(), Theme::warning_tint(), IconName::TriangleAlert),
                    ValidationStatus::Errors => (Theme::error(), Theme::error_tint(), IconName::CircleX),
                };
                let heading = i18n::validation_status(report.status);
                let full_report = report.messages.join("\n");

                let mut box_div = div()
                    .p_4()
                    .rounded_lg()
                    .bg(rgba(bg))
                    .border_1()
                    .border_color(rgba(Theme::with_alpha(color, 0x33)))
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        rtl_row()
                            .items_center()
                            .gap_3()
                            .child(status_badge(
                                icon,
                                16.0,
                                28.0,
                                Theme::with_alpha(color, 0x2c),
                                color,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(color))
                                    .child(heading),
                            )
                            .when(!report.messages.is_empty(), |r| {
                                r.child(button_with_icon(
                                    "val-copy",
                                    Icon::new(IconName::Copy),
                                    i18n::tr("Copy", "نسخ"),
                                    false,
                                    move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(full_report.clone()));
                                        crate::presentation::shell::toast(cx, 
                                            i18n::tr("Report copied to clipboard", "تم نسخ التقرير"),
                                            true,
                                        );
                                    },
                                ))
                            }),
                    );

                if !report.messages.is_empty() {
                    let mut log = div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(Theme::input_bg()))
                        .border_1()
                        .border_color(rgb(Theme::border()))
                        .flex()
                        .flex_col()
                        .gap_1();
                    for line in report.messages.iter().take(MAX_LINES) {
                        log = log.child(
                            div()
                                .text_xs()
                                .text_color(rgb(Theme::text_muted()))
                                .child(crate::presentation::components::ui::display_line(line)),
                        );
                    }
                    if report.messages.len() > MAX_LINES {
                        log = log.child(
                            div()
                                .mt_1()
                                .text_xs()
                                .text_color(rgb(Theme::text_dim()))
                                .child(i18n::shape_if_ar(&format!(
                                    "… {} {}",
                                    i18n::tr("additional lines:", "سطور إضافية:"),
                                    report.messages.len() - MAX_LINES
                                ))),
                        );
                    }
                    box_div = box_div.child(log);
                }
                box_div
            }
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "val",
                    message.clone(),
                    details.clone(),
                    show,
                    details.as_ref().map(|_| {
                        Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                            entity.update(cx, |v, cx| {
                                v.show_details = !show;
                                cx.notify();
                            });
                        }) as _
                    }),
                )
            }
        }
    }
}

impl Render for ValidateView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let picked = self.picked.clone();
        let password_input = self.password_input.clone();
        let cancel_token = self.cancel.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-validate",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = browse_entity.clone();
                        move |_, _, cx| {
                            if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                                e.update(cx, |v, cx| {
                                    v.set_picked(p);
                                    cx.notify();
                                });
                            }
                        }
                    },
                ))
            })
            .when_some(self.picked.as_ref(), |c, path| {
                c.child(picked_file_card(
                    "val-in",
                    i18n::tr("PDF file", "ملف PDF"),
                    path,
                    running,
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            browse_entity.update(cx, |v, cx| {
                                v.set_picked(p);
                                cx.notify();
                            });
                        }
                    },
                    move |_, _, cx| {
                        clear_entity.update(cx, |v, cx| {
                            v.picked = None;
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(i18n::tr(
                        "Password (only if the PDF is encrypted)",
                        "كلمة المرور (فقط لو الملف مشفر)",
                    )))
                    .child(text_field(password_input.clone(), Theme::FIELD_STD)),
            )
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "validate",
                    Icon::new(IconName::ShieldCheck),
                    if running {
                        i18n::tr("Validating…", "جارٍ التحقق…")
                    } else {
                        i18n::tr("Validate PDF", "التحقق من PDF")
                    },
                    running,
                    move |_, _, cx| {
                        let Some(path) = picked.clone() else {
                            entity.update(cx, |v, cx| {
                                v.status = Status::Failed {
                                    message: i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا."),
                                    details: None,
                                };
                                cx.notify();
                            });
                            return;
                        };
                        let Some(engine) = engine.clone() else {
                            entity.update(cx, |v, cx| {
                                v.status = Status::Failed {
                                    message: i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()),
                                    details: None,
                                };
                                cx.notify();
                            });
                            return;
                        };
                        let pw_text = password_input.read(cx).content().to_string();
                        let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let work = cx.background_executor().spawn(async move {
                            validate(&scoped, &path, pw.as_deref())
                        });
                        let entity2 = entity.clone();
                        entity.update(cx, |v, cx| {
                            v.status = Status::Running;
                            v.show_details = false;
                            v.task = Some(cx.spawn(async move |_, cx| {
                                let result = work.await;
                                cx.update(|cx| {
                                    entity2.update(cx, |v, cx| {
                                        v.status = match result {
                                            Ok(report) => Status::Done(report),
                                            Err(e) => Status::Failed {
                                                message: i18n::shape_if_ar(&e.user_message()),
                                                details: e.details().map(str::to_owned),
                                            },
                                        };
                                        match &v.status {
                                            Status::Done(_) => { crate::presentation::components::ui::record_history("Validate PDF", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Validate PDF", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
                                            _ => {}
                                        }
                                        v.task = None;
                                        cx.notify();
                                    });
                                });
                            }));
                            cx.notify();
                        });
                    },
                )),
            )
            .child(self.status_panel(cx))
    }
}
