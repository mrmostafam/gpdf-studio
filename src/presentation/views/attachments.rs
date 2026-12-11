use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{
    add_attachment, copy_attachments, extract_attachment, list_attachments, AttachmentEntry,
    EngineHandle, PdfEngine,
};
use crate::domain::error::AppError;
use crate::presentation::components::button::button;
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
            filename_input: cx.new(|cx| TextInput::new(cx, "Displayed name (blank = file name)", false)),
            desc_input: cx.new(|cx| TextInput::new(cx, "Description (optional)", false)),
            copy_source: None,
            prefix_input: cx.new(|cx| TextInput::new(cx, "Key prefix (optional)", false)),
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
                                match &v.status { Status::Done(_) => crate::presentation::shell::toast("Operation completed successfully", true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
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
            Status::Idle => panel.child(div().text_color(rgb(Theme::text_muted())).child("Pick a PDF and a file to embed, choose output, then click Add Attachment. Use List to see embedded files.")),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child("Working…")),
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
            
            .child(file_row(
                "PDF file",
                self.picked.as_ref(),
                "No file selected",
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        browse_entity.update(cx, |v, cx| {
                            v.picked = Some(p);
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(file_row(
                "File to embed",
                self.attach_file.as_ref(),
                "No file selected",
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().pick_file() {
                        attach_entity.update(cx, |v, cx| {
                            v.attach_file = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(Self::label("Displayed name (optional)"))
            .child(div().max_w(px(320.0)).child(filename_input.clone()))
            .child(Self::label("Description (optional)"))
            .child(div().max_w(px(320.0)).child(desc_input.clone()))
            .child(file_row(
                "Output PDF",
                self.output.as_ref(),
                "No output chosen",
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
                    .child(button(
                        "attach-add",
                        if running { "Working…" } else { "Add Attachment" },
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
                                fail("Choose a PDF file first.".into());
                                return;
                            };
                            let Some(file) = attach_file.clone() else {
                                fail("Choose a file to embed first.".into());
                                return;
                            };
                            let Some(output) = output.clone() else {
                                fail("Choose an output PDF first.".into());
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
                                            match &v.status { Status::Done(_) => crate::presentation::shell::toast("Operation completed successfully", true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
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
                        "List Attachments",
                        false,
                        move |_, _, cx| {
                            let mut fail = |msg: String| {
                                entity_list.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(pdf) = picked_list.clone() else {
                                fail("Choose a PDF file first.".into());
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
                                            match &v.status { Status::Done(_) => crate::presentation::shell::toast("Operation completed successfully", true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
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
            .child(Self::label("Copy attachments from another PDF"))
            .child(file_row(
                "Source PDF",
                self.copy_source.as_ref(),
                "No source chosen",
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        copy_src_entity.update(cx, |v, cx| {
                            v.copy_source = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(Self::label("Key prefix (optional)"))
            .child(div().max_w(px(320.0)).child(prefix_input.clone()))
            .child(
                div().flex().flex_row().gap_3().items_center().child(button(
                    "attach-copy",
                    "Copy Attachments to Output",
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
                            fail("Choose the destination PDF first.".into());
                            return;
                        };
                        let Some(source) = copy_source.clone() else {
                            fail("Choose a source PDF first.".into());
                            return;
                        };
                        let Some(output) = output_copy.clone() else {
                            fail("Choose an output PDF first.".into());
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
                                        match &v.status { Status::Done(_) => crate::presentation::shell::toast("Operation completed successfully", true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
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
