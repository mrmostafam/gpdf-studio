use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{
    add_attachment, copy_attachments, extract_attachment, list_attachments, AttachmentEntry,
    EngineHandle, PdfEngine,
};
use crate::domain::error::AppError;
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
    Done(String),
    Failed { message: String, details: Option<String> },
}

/// Attachments tool: embed a file into a PDF, list embedded files, extract them.
pub struct AttachmentsView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    attach_file: Option<PathBuf>,
    output: Option<PathBuf>,
    filename_input: Entity<TextInput>,
    desc_input: Entity<TextInput>,
    copy_source: Option<PathBuf>,
    prefix_input: Entity<TextInput>,
    entries: Vec<AttachmentEntry>,
    status: Status,
    task: Option<Task<()>>,
}

impl AttachmentsView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            attach_file: None,
            output: None,
            filename_input: cx.new(|cx| TextInput::new_localized(cx, "Displayed name (blank = file name)", "الاسم المعروض (فارغ = اسم الملف)", false)),
            desc_input: cx.new(|cx| TextInput::new_localized(cx, "Description (optional)", "الوصف (اختياري)", false)),
            copy_source: None,
            prefix_input: cx.new(|cx| TextInput::new_localized(cx, "Key prefix (optional)", "بادئة المفتاح (اختياري)", false)),
            entries: Vec::new(),
            status: Status::Idle,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn label(text: &str) -> gpui_kit::Div {
        div().text_sm().text_color(rgb(Theme::text_muted())).child(text.to_string())
    }

    fn entry_row(entity: Entity<Self>, pdf: PathBuf, entry: AttachmentEntry) -> impl IntoElement {
        let key = entry.key.clone();
        let shown = entry.filename.clone().unwrap_or_else(|| entry.key.clone());
        let desc = entry.description.clone().unwrap_or_default();
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .child(
                div().flex_1().flex().flex_col()
                    .child(div().text_color(rgb(Theme::text())).child(shown))
                    .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(format!("key: {key} {desc}"))),
            )
            .child(button(format!("attach-ext-{key}"), "Extract…", false, move |_, _, cx| {
                let Some(dest) = rfd::FileDialog::new().set_file_name(&key).save_file() else { return };
                let Some(engine) = entity.read(cx).engine.lock().unwrap().clone() else { return };
                let pdf = pdf.clone();
                let key = key.clone();
                let dest2 = dest.clone();
                let work = cx.background_executor().spawn(async move {
                    extract_attachment(engine.as_ref(), &pdf, &key, &dest2)
                });
                let e2 = entity.clone();
                entity.update(cx, |v, cx| {
                    v.status = Status::Running;
                    v.task = Some(cx.spawn(async move |_, cx| {
                        let result = work.await;
                        cx.update(|cx| {
                            e2.update(cx, |v, cx| {
                                v.status = match result {
                                    Ok(()) => Status::Done(format!("Extracted to {}", dest.display())),
                                    Err(e) => Status::Failed { message: e.user_message(), details: e.details().map(str::to_owned) },
                                };
                                match &v.status { Status::Done(_) => crate::presentation::shell::toast(crate::presentation::i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
                                            v.task = None;
                                cx.notify();
                            });
                        });
                    }));
                    cx.notify();
                });
            }))
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(div().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("Pick a PDF and a file to embed, choose output, then click Add Attachment. Use List to see embedded files.", "اختر PDF وملفًا للتضمين وملف إخراج ثم اضغط إضافة مرفق. استخدم العرض لرؤية المرفقات."))),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Working…", "جارٍ العمل…"))),
            Status::Done(msg) => panel.child(div().text_color(rgb(0x46a758)).child(msg.clone())),
            Status::Failed { message, details } => {
                panel = panel.child(div().text_color(rgb(0xe5484d)).child(message.clone()));
                if let Some(d) = details {
                    panel = panel.child(div().mt_2().text_sm().text_color(rgb(Theme::text_muted())).child(d.clone()));
                }
                panel
            }
        };
        panel
    }
}

impl Render for AttachmentsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let attach_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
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
        let copy_src_entity = cx.entity();
        let picked_copy = picked.clone();
        let engine_copy = engine.clone();
        let entity_copy = entity.clone();
        let output_copy = output.clone();
        let running = matches!(self.status, Status::Running);

        let entry_rows: Vec<_> = self
            .entries
            .iter()
            .filter_map(|e| picked.clone().map(|p| (p, e.clone())))
            .map(|(p, e)| Self::entry_row(entity.clone(), p, e))
            .collect();

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-attachments", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
                    let e = entity.clone();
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
            .child(Self::label(&crate::presentation::i18n::tr("Displayed name (optional)", "الاسم المعروض (اختياري)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(filename_input.clone()))
            .child(Self::label(&crate::presentation::i18n::tr("Description (optional)", "الوصف (اختياري)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(desc_input.clone()))
            .child(file_row(
                &crate::presentation::i18n::tr("File to embed", "الملف المراد تضمينه"),
                self.attach_file.as_ref(),
                &crate::presentation::i18n::tr("No file selected", "لم يتم اختيار ملف"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        attach_entity.update(cx, |v, cx| {
                            v.attach_file = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(file_row(
                &crate::presentation::i18n::tr("Output PDF", "PDF الإخراج"),
                self.output.as_ref(),
                &crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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
                div().flex().flex_row().gap_3().items_center()
                    .child(button_with_icon(
                        "attach-add",
                        Icon::new(IconName::Paperclip),
                        if running { crate::presentation::i18n::tr("Working…", "جارٍ العمل…") } else { crate::presentation::i18n::tr("Add Attachment", "إضافة مرفق") },
                        true,
                        move |_, _, cx| {
                            let fname = filename_input.read(cx).content().trim().to_string();
                            let desc = desc_input.read(cx).content().trim().to_string();
                            let mut fail = |msg: String| {
                                entity_add.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(pdf) = picked_add.clone() else {
                                fail(crate::presentation::i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا.").into());
                                return;
                            };
                            let Some(file) = attach_file.clone() else {
                                fail(crate::presentation::i18n::tr("Choose a file to embed first.", "اختر ملفًا للتضمين أولًا.").into());
                                return;
                            };
                            let Some(output) = output.clone() else {
                                fail(crate::presentation::i18n::tr("Choose an output PDF first.", "اختر PDF إخراج أولًا.").into());
                                return;
                            };
                            let Some(engine) = engine_add.clone() else {
                                fail(AppError::QpdfNotFound.user_message());
                                return;
                            };
                            let fname = if fname.is_empty() { None } else { Some(fname) };
                            let desc = if desc.is_empty() { None } else { Some(desc) };
                let work = cx.background_executor().spawn(async move {
                                add_attachment(engine.as_ref(), &pdf, &file, fname, desc, &output)
                                    .map(|r| r.output)
                            });
                            let e2 = entity_add.clone();
                            entity_add.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        e2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(out) => Status::Done(format!("Attachment added → {}", out.display())),
                                                Err(e) => Status::Failed { message: e.user_message(), details: e.details().map(str::to_owned) },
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
                    ))
                    .child(button(
                        "attach-list",
                        crate::presentation::i18n::tr("List Attachments", "عرض المرفقات"),
                        false,
                        move |_, _, cx| {
                            let mut fail = |msg: String| {
                                entity_list.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(pdf) = picked_list.clone() else {
                                fail(crate::presentation::i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا.").into());
                                return;
                            };
                            let Some(engine) = engine_list.clone() else {
                                fail(AppError::QpdfNotFound.user_message());
                                return;
                            };
                let work = cx.background_executor().spawn(async move {
                                list_attachments(engine.as_ref(), &pdf)
                            });
                            let e2 = entity_list.clone();
                            entity_list.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        e2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(list) => {
                                                    let n = list.len();
                                                    v.entries = list;
                                                    Status::Done(format!("{n} attachment(s) embedded"))
                                                }
                                                Err(e) => Status::Failed { message: e.user_message(), details: e.details().map(str::to_owned) },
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
                    )),
            )
            .child(Self::label(&crate::presentation::i18n::tr("Copy attachments from another PDF", "نسخ مرفقات من PDF آخر")))
            .child(Self::label(&crate::presentation::i18n::tr("Key prefix (optional)", "بادئة المفتاح (اختياري)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(prefix_input.clone()))
            .child(
                div().flex().flex_row().gap_3().items_center().child(button(
                    "attach-copy",
                    crate::presentation::i18n::tr("Copy Attachments to Output", "نسخ المرفقات إلى الإخراج"),
                    false,
                    move |_, _, cx| {
                        let prefix = prefix_input.read(cx).content().trim().to_string();
                        let mut fail = |msg: String| {
                            entity_copy.update(cx, |v, cx| {
                                v.status = Status::Failed { message: msg, details: None };
                                cx.notify();
                            });
                        };
                        let Some(pdf) = picked_copy.clone() else {
                            fail(crate::presentation::i18n::tr("Choose the destination PDF first.", "اختر PDF الوجهة أولًا.").into());
                            return;
                        };
                        let Some(source) = copy_source.clone() else {
                            fail(crate::presentation::i18n::tr("Choose a source PDF first.", "اختر PDF مصدرًا أولًا.").into());
                            return;
                        };
                        let Some(output) = output_copy.clone() else {
                            fail(crate::presentation::i18n::tr("Choose an output PDF first.", "اختر PDF إخراج أولًا.").into());
                            return;
                        };
                        let Some(engine) = engine_copy.clone() else {
                            fail(AppError::QpdfNotFound.user_message());
                            return;
                        };
                        let prefix = if prefix.is_empty() { None } else { Some(prefix) };
                        let work = cx.background_executor().spawn(async move {
                            copy_attachments(engine.as_ref(), &pdf, &source, prefix, &output)
                                .map(|r| r.output)
                        });
                        let e2 = entity_copy.clone();
                        entity_copy.update(cx, |v, cx| {
                            v.status = Status::Running;
                            v.task = Some(cx.spawn(async move |_, cx| {
                                let result = work.await;
                                cx.update(|cx| {
                                    e2.update(cx, |v, cx| {
                                        v.status = match result {
                                            Ok(out) => Status::Done(format!("Attachments copied → {}", out.display())),
                                            Err(e) => Status::Failed { message: e.user_message(), details: e.details().map(str::to_owned) },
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
                )),
            )
            .child(self.status_panel());

        if !entry_rows.is_empty() {
            root = root.child(div().flex().flex_col().gap_2().children(entry_rows));
        }
        root
    }
}
