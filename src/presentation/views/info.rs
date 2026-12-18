use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, rgb, Context, Entity, Render, Task, Window};

use crate::application::{get_info_with_password, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::info::PdfInfo;
use crate::presentation::components::button::action_button;
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{format_bytes, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, kv_row, rtl_row, section_card, status_error, status_idle,
};
use crate::presentation::i18n;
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
    cancel: Arc<AtomicBool>,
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
                "Choose a PDF file, then click Inspect PDF.",
                "اختر ملف PDF ثم اضغط فحص PDF.",
            )),
            Status::Running => {
                let entity = cx.entity();
                crate::presentation::components::ui::status_running_cancel(
                    i18n::tr("Inspecting PDF…", "جارٍ فحص PDF…"),
                    "info-cancel",
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        });
                    },
                )
            }
            Status::Done(info) => {
                let yn = |b: Option<bool>| match b {
                    Some(true) => i18n::tr("Yes", "نعم"),
                    Some(false) => i18n::tr("No", "لا"),
                    None => i18n::tr("Unknown", "غير معروف"),
                };
                let mut card = section_card(i18n::tr("Document Summary", "ملخص المستند"))
                    .child(kv_row(
                        i18n::tr("Pages", "الصفحات"),
                        info.page_count.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
                    ))
                    .child(kv_row(
                        i18n::tr("PDF version", "إصدار PDF"),
                        info.pdf_version.clone().unwrap_or_else(|| "—".into()),
                    ))
                    .child(kv_row(
                        i18n::tr("Encrypted", "مشفر"),
                        if info.encrypted { i18n::tr("Yes", "نعم") } else { i18n::tr("No", "لا") },
                    ))
                    .when(info.capabilities.is_some(), |p| {
                        p.child(kv_row(
                            i18n::tr("Permissions", "الأذونات"),
                            info.capabilities.clone().unwrap(),
                        ))
                    })
                    .child(kv_row(i18n::tr("Linearized", "مُهيأ للويب"), yn(info.linearized)))
                    .child(kv_row(
                        i18n::tr("File size", "حجم الملف"),
                        info.file_size.map(format_bytes).unwrap_or_else(|| "—".into()),
                    ));

                if info.encrypted && info.page_count.is_none() {
                    card = card.child(
                        div()
                            .mt_2()
                            .text_xs()
                            .text_color(rgb(Theme::warning()))
                            .child(i18n::tr(
                                "This file is password-protected; enter its password above and inspect again.",
                                "هذا الملف محمي بكلمة مرور؛ اكتبها بالأعلى وافحص مرة أخرى.",
                            )),
                    );
                }
                card
            }
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "info",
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

impl Render for InfoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let password_input = self.password_input.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-info",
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
                    "info-in",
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
                section_card(i18n::tr("Credentials (Optional)", "بيانات الدخول (اختياري)"))
                    .child(field_label(i18n::tr(
                        "Password (only if the PDF is encrypted)",
                        "كلمة المرور (إذا كان PDF مشفرًا)",
                    )))
                    .child(crate::presentation::components::ui::text_field(password_input.clone(), Theme::FIELD_STD)),
            )
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "inspect",
                    Icon::new(IconName::Info),
                    if running {
                        i18n::tr("Inspecting…", "جارٍ الفحص…")
                    } else {
                        i18n::tr("Inspect PDF", "فحص PDF")
                    },
                    running,
                    move |_, _, cx| {
                        let password = password_input.read(cx).content().to_string();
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
                                    details: AppError::QpdfNotFound.details().map(str::to_owned),
                                };
                                cx.notify();
                            });
                            return;
                        };
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let work = cx.background_executor().spawn(async move {
                            get_info_with_password(&scoped, &path, Some(&password))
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
                                            Ok(info) => Status::Done(info),
                                            Err(e) => Status::Failed {
                                                message: i18n::shape_if_ar(&e.user_message()),
                                                details: e.details().map(str::to_owned),
                                            },
                                        };
                                        match &v.status {
                                            Status::Done(_) => { crate::presentation::components::ui::record_history("PDF Information", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("PDF Information", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
