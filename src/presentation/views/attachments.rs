use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Context, Entity, FontWeight, Render, Task, Window};

use crate::application::{
    add_attachment, copy_attachments, extract_attachment, list_attachments, AttachmentEntry,
    EngineHandle,
};
use crate::domain::error::AppError;
use crate::presentation::components::button::{action_button, button_with_icon_state};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row_id, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card, status_error, status_idle, status_success,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done { message: String, reveal: Option<PathBuf> },
    BatchDone { done: usize, failed: usize, first_error: Option<String> },
    Failed { message: String, details: Option<String> },
}

/// Attachments tool: embed a file into a PDF, list embedded files, extract or copy them.
pub struct AttachmentsView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    attach_file: Option<PathBuf>,
    output: Option<PathBuf>,
    filename_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    copy_source: Option<PathBuf>,
    prefix_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    entries: Vec<AttachmentEntry>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl AttachmentsView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            attach_file: None,
            output: None,
            filename_input: cx.new(|cx| TextInput::new_localized(cx, "Displayed name (blank = file name)", "الاسم المعروض (فارغ = اسم الملف)", false)),
            desc_input: cx.new(|cx| TextInput::new_localized(cx, "Description (optional)", "الوصف (اختياري)", false)),
            copy_source: None,
            prefix_input: cx.new(|cx| TextInput::new_localized(cx, "Key prefix (optional)", "بادئة المفتاح (اختياري)", false)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password for the main PDF (only if encrypted)", "كلمة المرور للملف الرئيسي (فقط لو مشفر)", true)),
            cancel: Arc::new(AtomicBool::new(false)),
            entries: Vec::new(),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        // Change… replaces the primary input (and drops batch extras);
        // `add_files` alone would append it to the old batch instead.
        if matches!(self.status, Status::Running) {
            return;
        }
        crate::presentation::components::ui::clear_primary(&mut self.picked, &mut self.extra_files, &mut self.output);
        self.add_files(vec![path]);
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if matches!(self.status, Status::Running) {
            return;
        }
        for path in files {
            if self.picked.is_none() {
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "with-attachment");
                self.picked = Some(path);
                self.entries.clear();
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
    }

    fn entry_row(entity: Entity<Self>, pdf: PathBuf, entry: AttachmentEntry, busy: bool) -> impl IntoElement {
        let key = entry.key.clone();
        let shown = entry.filename.clone().unwrap_or_else(|| entry.key.clone());
        let shown = if crate::presentation::i18n::is_ar() {
            crate::presentation::arabic_shape::visual(&shown)
        } else {
            shown
        };
        let desc = entry.description.clone().unwrap_or_default();
        let desc = if crate::presentation::i18n::is_ar() {
            crate::presentation::arabic_shape::visual(&desc)
        } else {
            desc
        };
        let is_ar = i18n::is_ar();

        rtl_row()
            .items_center()
            .gap_3()
            .px_3()
            .py_2p5()
            .rounded_lg()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .child(
                div()
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded_md()
                    .bg(rgba(Theme::accent_tint()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(Icon::new(IconName::Paperclip).size(px(14.0)).text_color(rgb(Theme::accent()))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(is_ar, |d| d.items_end())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(Theme::text()))
                            .child(crate::presentation::components::ui::display_line(&shown)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(Theme::text_dim()))
                            .child(crate::presentation::components::ui::display_line(
                                &if desc.is_empty() { format!("key: {key}") } else { format!("key: {key} • {desc}") },
                            )),
                    ),
            )
            .child(button_with_icon_state(
                format!("attach-ext-{key}"),
                Icon::new(IconName::FileDown),
                i18n::tr("Extract…", "استخراج…"),
                false,
                busy,
                move |_, _, cx| {
                    let Some(dest) = rfd::FileDialog::new().set_file_name(&key).save_file() else { return };
                    let Some(engine) = entity.read(cx).engine.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
                    let pdf = pdf.clone();
                    let key = key.clone();
                    let dest2 = dest.clone();
                    let pw_text = entity.read(cx).password_input.read(cx).content().to_string();
                    let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                    let scoped = crate::application::ScopedEngine::new(engine.clone(), entity.read(cx).cancel.clone());
                    let work = cx.background_executor().spawn(async move {
                        extract_attachment(&scoped, &pdf, &key, &dest2, pw.as_deref())
                    });
                    let e2 = entity.clone();
                    entity.update(cx, |v, cx| {
                        v.status = Status::Running;
                        v.show_details = false;
                        v.task = Some(cx.spawn(async move |_, cx| {
                            let result = work.await;
                            cx.update(|cx| {
                                e2.update(cx, |v, cx| {
                                    v.status = match result {
                                        Ok(()) => Status::Done {
                                            message: i18n::shape_if_ar(&format!(
                                                "{} {}",
                                                i18n::tr("Extracted to", "تم الاستخراج إلى"),
                                                dest.display()
                                            )),
                                            reveal: Some(dest),
                                        },
                                        Err(e) => Status::Failed {
                                            message: i18n::shape_if_ar(&e.user_message()),
                                            details: e.details().map(str::to_owned),
                                        },
                                    };
                                    match &v.status {
                                        Status::Done { .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                        Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            ))
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        match &self.status {
            Status::Idle => status_idle(i18n::tr(
                "Pick a PDF and a file to add, choose an output PDF, then click Add Attachment. Use List to inspect embedded files.",
                "اختر PDF وملفًا لإضافته وملف إخراج ثم اضغط إضافة مرفق. استخدم عرض المرفقات لرؤية الملفات المضمّنة.",
            )),
            Status::Running => {
                let entity = cx.entity();
                crate::presentation::components::ui::status_running_cancel(
                    i18n::tr("Processing attachments…", "جارٍ معالجة المرفقات…"),
                    "attachments-cancel",
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        });
                    },
                )
            }
            Status::Done { message, reveal } => status_success(
                "att",
                message.clone(),
                None,
                reveal.clone(),
            ),
            Status::BatchDone { done, failed, first_error } => {
                if *failed == 0 {
                    status_success("att", i18n::tr("Batch complete", "اكتملت الدفعة"), Some(format!("{done} {}", i18n::tr("files done", "ملفات تمت"))), None)
                } else {
                    status_error("att", first_error.clone().unwrap_or_else(|| i18n::tr("Some files failed", "فشلت بعض الملفات")), Some(format!("{done} done, {failed} failed")), false, None)
                }
            }
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "att",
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

impl Render for AttachmentsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let attach_entity = cx.entity();
        let out_entity = cx.entity();
        let copy_src_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let picked_add = picked.clone();
        let engine_add = engine.clone();
        let entity_add = entity.clone();
        let picked_list = picked.clone();
        let engine_list = engine.clone();
        let entity_list = entity.clone();
        let attach_file = self.attach_file.clone();
        let output = self.output.clone();
        let filename_input = self.filename_input.clone();
        let desc_input = self.desc_input.clone();
        let copy_source = self.copy_source.clone();
        let prefix_input = self.prefix_input.clone();
        let password_input = self.password_input.clone();
        let password_add = password_input.clone();
        let password_copy = password_input.clone();
        let password_list = password_input.clone();
        let cancel_add = self.cancel.clone();
        let cancel_copy = self.cancel.clone();
        let cancel_list = self.cancel.clone();
        let picked_copy = picked.clone();
        let engine_copy = engine.clone();
        let entity_copy = entity.clone();
        let output_copy = output.clone();
        let running = matches!(self.status, Status::Running);

        // Cap rendered rows: a hostile PDF can embed thousands of entries.
        let entry_rows: Vec<_> = self
            .entries
            .iter()
            .filter_map(|e| picked.clone().map(|p| (p, e.clone())))
            .take(100)
            .map(|(p, e)| Self::entry_row(entity.clone(), p, e, running))
            .collect();

        let embed_card = section_card(i18n::tr("Add a New Attachment", "إضافة مرفق جديد"))
            .child(file_row_id(
                "att-file",
                i18n::tr("File to add", "الملف المراد إضافته"),
                self.attach_file.as_ref(),
                i18n::tr("No file selected", "لم يتم اختيار ملف"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        attach_entity.update(cx, |v, cx| {
                            v.attach_file = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(field_label(i18n::tr("Displayed name (optional)", "الاسم المعروض (اختياري)")))
            .child(crate::presentation::components::ui::text_field(filename_input.clone(), Theme::FIELD_STD))
            .child(field_label(i18n::tr("Description (optional)", "الوصف (اختياري)")))
            .child(crate::presentation::components::ui::text_field(desc_input.clone(), Theme::FIELD_STD))
            .child(field_label(i18n::tr("Password for the main PDF (only if encrypted)", "كلمة المرور للملف الرئيسي (فقط لو مشفر)")))
            .child(crate::presentation::components::ui::text_field(password_input.clone(), Theme::FIELD_STD));

        let copy_card = section_card(i18n::tr("Copy Attachments from Another PDF", "نسخ المرفقات من ملف PDF آخر"))
            .child(file_row_id(
                "att-copy-src",
                i18n::tr("Source PDF", "ملف PDF المصدر"),
                self.copy_source.as_ref(),
                i18n::tr("No source chosen", "لم يتم اختيار مصدر"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        copy_src_entity.update(cx, |v, cx| {
                            v.copy_source = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(field_label(i18n::tr("Key prefix (optional)", "بادئة المفتاح (اختياري)")))
            .child(crate::presentation::components::ui::text_field(prefix_input.clone(), Theme::FIELD_STD))
            .child(
                rtl_row().child(button_with_icon_state(
                    "attach-copy",
                    Icon::new(IconName::Copy),
                    i18n::tr("Copy Attachments to Output", "نسخ المرفقات إلى الإخراج"),
                    false,
                    running,
                    move |_, _, cx| {
                        let prefix = prefix_input.read(cx).content().trim().to_string();
                        let pw_text = password_copy.read(cx).content().to_string();
                        let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                        let mut fail = |msg: String| {
                            entity_copy.update(cx, |v, cx| {
                                v.status = Status::Failed { message: msg, details: None };
                                cx.notify();
                            });
                        };
                        let Some(pdf) = picked_copy.clone() else {
                            fail(i18n::tr("Choose the destination PDF first.", "اختر PDF الوجهة أولًا."));
                            return;
                        };
                        let Some(source) = copy_source.clone() else {
                            fail(i18n::tr("Choose a source PDF first.", "اختر PDF مصدرًا أولًا."));
                            return;
                        };
                        let Some(output) = output_copy.clone() else {
                            fail(i18n::tr("Choose an output PDF first.", "اختر PDF إخراج أولًا."));
                            return;
                        };
                        let Some(engine) = engine_copy.clone() else {
                            fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                            return;
                        };
                        let prefix = if prefix.is_empty() { None } else { Some(prefix) };
                        cancel_copy.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_copy.clone());
                        let work = cx.background_executor().spawn(async move {
                            copy_attachments(&scoped, &pdf, &source, prefix, &output, pw.as_deref())
                                .map(|r| r.output)
                        });
                        let e2 = entity_copy.clone();
                        entity_copy.update(cx, |v, cx| {
                            v.status = Status::Running;
                            v.show_details = false;
                            v.task = Some(cx.spawn(async move |_, cx| {
                                let result = work.await;
                                cx.update(|cx| {
                                    e2.update(cx, |v, cx| {
                                        v.status = match result {
                                            Ok(out) => Status::Done {
                                                message: i18n::shape_if_ar(&format!(
                                                    "{} → {}",
                                                    i18n::tr("Attachments copied", "تم نسخ المرفقات"),
                                                    out.display()
                                                )),
                                                reveal: Some(out),
                                            },
                                            Err(e) => Status::Failed {
                                                message: i18n::shape_if_ar(&e.user_message()),
                                                details: e.details().map(str::to_owned),
                                            },
                                        };
                                        match &v.status {
                                            Status::Done { .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            );

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-attachments",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = entity.clone();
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
                    "att-in",
                    i18n::tr("Target PDF", "ملف PDF المستهدف"),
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
                            crate::presentation::components::ui::clear_primary(&mut v.picked, &mut v.extra_files, &mut v.output);
                            v.entries.clear();
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            })
            .child(embed_card)
            .child(file_row_id(
                "att-out",
                i18n::tr("Output PDF", "ملف PDF الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("with-attachment.pdf")
                        .save_file()
                    {
                        out_entity.update(cx, |v, cx| {
                            v.output = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(
                rtl_row()
                    .gap_3()
                    .items_center()
                    .child(action_button(
                        "attach-add",
                        Icon::new(IconName::Paperclip),
                        if running {
                            i18n::tr("Adding attachment…", "جارٍ إضافة المرفق…")
                        } else {
                            i18n::tr("Add Attachment", "إضافة مرفق")
                        },
                        running,
                        move |_, _, cx| {
                            let fname = filename_input.read(cx).content().trim().to_string();
                            let desc = desc_input.read(cx).content().trim().to_string();
                            let pw_text = password_add.read(cx).content().to_string();
                            let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                            let mut fail = |msg: String| {
                                entity_add.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(pdf) = picked_add.clone() else {
                                fail(i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا."));
                                return;
                            };
                            let Some(file) = attach_file.clone() else {
                                fail(i18n::tr("Choose a file to add first.", "اختر ملفًا لإضافته أولًا."));
                                return;
                            };
                            let Some(output) = output.clone() else {
                                fail(i18n::tr("Choose an output PDF first.", "اختر PDF إخراج أولًا."));
                                return;
                            };
                            let Some(engine) = engine_add.clone() else {
                                fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                                return;
                            };
                            let fname = if fname.is_empty() { None } else { Some(fname) };
                            let desc = if desc.is_empty() { None } else { Some(desc) };
                            cancel_add.store(false, Ordering::Relaxed);
                            let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_add.clone());
                            let all_files: Vec<PathBuf> = picked_add.iter().cloned().chain(extra_files.iter().cloned()).collect();
                            if all_files.len() > 1 {
                                let work = cx.background_executor().spawn(async move {
                                    crate::presentation::components::ui::run_batch("Attachments", &all_files, "with-attachment", |input, output| {
                                        add_attachment(&scoped, input, &file, fname.clone(), desc.clone(), output, pw.as_deref()).map(|_| ())
                                    })
                                });
                                let e2 = entity_add.clone();
                                entity_add.update(cx, |v, cx| {
                                    v.status = Status::Running;
                                    v.show_details = false;
                                    v.task = Some(cx.spawn(async move |_, cx| {
                                        let outcome = work.await;
                                        cx.update(|cx| {
                                            e2.update(cx, |v, cx| {
                                                let (done, failed) = (outcome.done, outcome.failed);
                                                v.status = Status::BatchDone { done, failed, first_error: outcome.first_error.clone() };
                                                if failed == 0 {
                                                    crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true);
                                                } else {
                                                    crate::presentation::shell::toast(cx, outcome.first_error.clone().unwrap_or_else(|| i18n::tr("Some files failed", "فشلت بعض الملفات")), false);
                                                }
                                                v.task = None;
                                                cx.notify();
                                            });
                                        });
                                    }));
                                    cx.notify();
                                });
                                return;
                            }
                            let work = cx.background_executor().spawn(async move {
                                add_attachment(&scoped, &pdf, &file, fname, desc, &output, pw.as_deref())
                                    .map(|r| r.output)
                            });
                            let e2 = entity_add.clone();
                            entity_add.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.show_details = false;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        e2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(out) => Status::Done {
                                                    message: i18n::shape_if_ar(&format!(
                                                        "{} → {}",
                                                        i18n::tr("Attachment added", "تمت إضافة المرفق"),
                                                        out.display()
                                                    )),
                                                    reveal: Some(out),
                                                },
                                                Err(e) => Status::Failed {
                                                    message: i18n::shape_if_ar(&e.user_message()),
                                                    details: e.details().map(str::to_owned),
                                                },
                                            };
                                            match &v.status {
                                                Status::Done { .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                                Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
                    ))
                    .child(button_with_icon_state(
                        "attach-list",
                        Icon::new(IconName::FileSearch),
                        i18n::tr("List Attachments", "عرض المرفقات"),
                        false,
                        running,
                        move |_, _, cx| {
                            let mut fail = |msg: String| {
                                entity_list.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(pdf) = picked_list.clone() else {
                                fail(i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا."));
                                return;
                            };
                            let Some(engine) = engine_list.clone() else {
                                fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                                return;
                            };
                            let pw_text = password_list.read(cx).content().to_string();
                            let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                            cancel_list.store(false, Ordering::Relaxed);
                            let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_list.clone());
                            let work = cx.background_executor().spawn(async move {
                                list_attachments(&scoped, &pdf, pw.as_deref())
                            });
                            let e2 = entity_list.clone();
                            entity_list.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.show_details = false;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        e2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(list) => {
                                                    let n = list.len();
                                                    v.entries = list;
                                                    Status::Done {
                                                        // Zero is a result, not a blank: say so and name the way to add one.
                                                        message: i18n::shape_if_ar(&if n == 0 {
                                                            i18n::tr(
                                                                "No attachments embedded in this PDF. Add one with “Add Attachment” above.",
                                                                "لا توجد مرفقات مضمّنة في هذا الملف. أضف واحدًا بـ«إضافة مرفق» أعلاه.",
                                                            )
                                                        } else {
                                                            format!(
                                                                "{n} {}",
                                                                if i18n::is_ar() { "مرفقًا مضمّنًا" } else if n == 1 { "attachment embedded" } else { "attachments embedded" }
                                                            )
                                                        }),
                                                        reveal: None,
                                                    }
                                                }
                                                Err(e) => Status::Failed {
                                                    message: i18n::shape_if_ar(&e.user_message()),
                                                    details: e.details().map(str::to_owned),
                                                },
                                            };
                                            match &v.status {
                                                Status::Done { .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                                Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Attachments", v.picked.as_deref(), None, false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            .child(copy_card)
            .when(!self.extra_files.is_empty(), |c| {
            c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "att", |v: &mut AttachmentsView, i| {
                v.extra_files.remove(i);
            }))
        })
        .child(self.status_panel(cx));

        if !entry_rows.is_empty() {
            let mut rows = div().flex().flex_col().gap_2().children(entry_rows);
            if self.entries.len() > 100 {
                rows = rows.child(div().text_xs().text_color(rgb(Theme::text_dim())).child(
                    i18n::shape_if_ar(&format!(
                        "… {} {}",
                        i18n::tr("and more:", "والمزيد:"),
                        self.entries.len() - 100
                    )),
                ));
            }
            root = root.child(
                section_card(i18n::tr("Embedded Attachments", "المرفقات المضمّنة"))
                    .child(rows),
            );
        }
        root
    }
}
