use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, Context, Entity, Render, Task, Window};

use crate::application::{get_metadata, set_page_labels, update_metadata, EngineHandle, MetadataReport};
use crate::domain::error::AppError;
use crate::presentation::components::button::{action_button, segmented_group, segmented_option};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card, status_error, status_idle, status_success,
};
use crate::presentation::i18n;

enum Status {
    Idle,
    Running,
    Done(MetadataReport),
    Failed { message: String, details: Option<String> },
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Metadata,
    Labels,
}

/// Editable document-info fields (empty value deletes the key on save).
const EDITABLE_KEYS: [&str; 5] = ["Title", "Author", "Subject", "Keywords", "Creator"];

/// Metadata & page labels tool: edit /Info fields or explicit page numbering.
pub struct MetadataView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    mode: Mode,
    title_input: Entity<TextInput>,
    author_input: Entity<TextInput>,
    subject_input: Entity<TextInput>,
    keywords_input: Entity<TextInput>,
    creator_input: Entity<TextInput>,
    labels_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl MetadataView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let text = |cx: &mut Context<Self>, hint: &'static str| {
            cx.new(|cx| TextInput::new_localized(cx, hint, hint, false))
        };
        Self {
            engine,
            picked: None,
            output: None,
            mode: Mode::Metadata,
            title_input: text(cx, "Document title"),
            author_input: text(cx, "Author"),
            subject_input: text(cx, "Subject"),
            keywords_input: text(cx, "Keywords, comma separated"),
            creator_input: text(cx, "Creator application"),
            labels_input: text(cx, "1:r, 5:D"),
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

    fn field_input(&self, key: &str) -> Option<Entity<TextInput>> {
        match key {
            "Title" => Some(self.title_input.clone()),
            "Author" => Some(self.author_input.clone()),
            "Subject" => Some(self.subject_input.clone()),
            "Keywords" => Some(self.keywords_input.clone()),
            "Creator" => Some(self.creator_input.clone()),
            _ => None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if matches!(self.status, Status::Running) {
            return;
        }
        crate::presentation::components::ui::record_recent(&path);
        crate::presentation::components::ui::replace_output(&mut self.output, &path, "metadata");
        self.picked = Some(path.clone());
        self.status = Status::Idle;
        // Prefill the fields with the file's current /Info values.
        if let Some(engine) = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            let entity = cx.entity();
            let pw_text = self.password_input.read(cx).content().to_string();
            let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
            self.cancel.store(false, Ordering::Relaxed);
            let scoped = crate::application::ScopedEngine::new(engine.clone(), self.cancel.clone());
            let guard_path = path.clone();
            cx.spawn(async move |_, cx| {
                let fields = cx
                    .background_executor()
                    .spawn(async move { get_metadata(&scoped, &path, pw.as_deref()) })
                    .await;
                let _ = cx.update(|cx| {
                    entity.update(cx, |v, cx| {
                        // Drop stale prefill if the user picked another file.
                        if v.picked.as_deref() != Some(guard_path.as_path()) {
                            cx.notify();
                            return;
                        }
                        if let Ok(fields) = fields {
                            for (key, value) in &fields {
                                if let Some(input) = v.field_input(key) {
                                    input.update(cx, |t, cx| t.set_content_no_window(value, cx));
                                }
                            }
                        }
                        cx.notify();
                    });
                });
            })
            .detach();
        }
    }

    fn mode_button(entity: Entity<Self>, mode: Mode, label: String, selected: bool) -> impl IntoElement {
        let id = match mode {
            Mode::Metadata => "md-mode-info",
            Mode::Labels => "md-mode-labels",
        };
        segmented_option(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.mode = mode;
                cx.notify();
            });
        })
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        match &self.status {
            Status::Idle => status_idle(i18n::tr(
                "Edit document info (title, author, …) or set explicit page labels like 1:r, 5:D. The original is never modified.",
                "حرّر معلومات المستند أو عيّن ترقيم صفحات صريحًا مثل 1:r, 5:D. الأصل لا يتغير أبدًا.",
            )),
            Status::Running => {
                let entity = cx.entity();
                crate::presentation::components::ui::status_running_cancel(
                    i18n::tr("Updating…", "جارٍ التحديث…"),
                    "metadata-cancel",
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        });
                    },
                )
            }
            Status::Done(report) => status_success(
                "md",
                i18n::tr("Update complete", "اكتمل التحديث"),
                Some(report.output.display().to_string()),
                Some(report.output.clone()),
            ),
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "md",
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

impl Render for MetadataView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let mode = self.mode;
        let title_input = self.title_input.clone();
        let author_input = self.author_input.clone();
        let subject_input = self.subject_input.clone();
        let keywords_input = self.keywords_input.clone();
        let creator_input = self.creator_input.clone();
        let labels_input = self.labels_input.clone();
        let password_input = self.password_input.clone();
        let cancel_token = self.cancel.clone();
        let running = matches!(self.status, Status::Running);

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-metadata",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = entity.clone();
                        move |_, _, cx| {
                            if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                                e.update(cx, |v, cx| {
                                    v.set_picked(p, cx);
                                    cx.notify();
                                });
                            }
                        }
                    },
                ))
            })
            .when_some(self.picked.as_ref(), |c, path| {
                c.child(picked_file_card(
                    "md-in",
                    i18n::tr("Input PDF", "ملف PDF المدخل"),
                    path,
                    running,
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            browse_entity.update(cx, |v, cx| {
                                v.set_picked(p, cx);
                                cx.notify();
                            });
                        }
                    },
                    move |_, _, cx| {
                        clear_entity.update(cx, |v, cx| {
                            v.picked = None;
                            v.output = None;
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            });

        root = root.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(field_label(i18n::tr(
                    "Password (only if the PDF is encrypted)",
                    "كلمة المرور (فقط لو الملف مشفر)",
                )))
                .child(crate::presentation::components::ui::text_field(password_input.clone(), crate::presentation::theme::Theme::FIELD_STD)),
        );

        root = root.child(
            section_card(i18n::tr("What to edit", "ماذا تحرّر"))
                .child(segmented_group()
                    .child(Self::mode_button(cx.entity(), Mode::Metadata, i18n::tr("Document info", "معلومات المستند"), mode == Mode::Metadata))
                    .child(Self::mode_button(cx.entity(), Mode::Labels, i18n::tr("Page labels", "تسميات الصفحات"), mode == Mode::Labels))),
        );

        if mode == Mode::Metadata {
            let mut card = section_card(i18n::tr("Document Info", "معلومات المستند"));
            for key in EDITABLE_KEYS {
                let input = self.field_input(key).unwrap();
                card = card
                    .child(field_label(i18n::tr(key, key)))
                    .child(crate::presentation::components::ui::text_field(input, crate::presentation::theme::Theme::FIELD_WIDE));
            }
            root = root.child(card);
        } else {
            root = root.child(
                section_card(i18n::tr("Page Labels", "تسميات الصفحات"))
                    .child(field_label(i18n::tr(
                        "Label specs (page:type/start/prefix, comma separated)",
                        "مواصفات التسمية (صفحة:نوع/بداية/بادئة، مفصولة بفاصلة)",
                    )))
                    .child(crate::presentation::components::ui::text_field(self.labels_input.clone(), crate::presentation::theme::Theme::FIELD_WIDE))
                    .child(div().text_xs().child(i18n::tr(
                        "Types: D = 1,2,3 · r = i,ii,iii · R = I,II,III · a/A = letters. Example: 1:r, 5:D numbers the first four pages in roman, then arabic from page 5.",
                        "الأنواع: D = 1,2,3 · r = i,ii,iii · R = I,II,III · a/A = حروف. مثال: 1:r, 5:D يجعل أول أربع صفحات بأرقام رومانية ثم عربية من صفحة 5.",
                    ))),
            );
        }

        root.child(file_row(
            i18n::tr("Output file", "ملف الإخراج"),
            self.output.as_ref(),
            i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
            move |_, _, cx| {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("PDF", &["pdf"])
                    .set_file_name("metadata.pdf")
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
            rtl_row().gap_3().items_center().child(action_button(
                "metadata-run",
                Icon::new(IconName::Tag),
                if running {
                    i18n::tr("Updating…", "جارٍ التحديث…")
                } else if mode == Mode::Metadata {
                    i18n::tr("Update Metadata", "تحديث المعلومات")
                } else {
                    i18n::tr("Set Page Labels", "تعيين تسميات الصفحات")
                },
                running,
                move |_, _, cx| {
                    // Read inputs before defining `fail` (it captures cx).
                    let field_inputs = [&title_input, &author_input, &subject_input, &keywords_input, &creator_input];
                    let fields: Vec<(String, String)> = EDITABLE_KEYS
                        .iter()
                        .zip(field_inputs.iter())
                        .map(|(key, inp)| (key.to_string(), inp.read(cx).content().trim().to_string()))
                        .collect();
                    let specs: Vec<String> = labels_input
                        .read(cx)
                        .content()
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let pw_text = password_input.read(cx).content().to_string();
                    let password = if pw_text.is_empty() { None } else { Some(pw_text) };
                    let mut fail = |msg: String| {
                        entity.update(cx, |v, cx| {
                            v.status = Status::Failed { message: msg, details: None };
                            cx.notify();
                        });
                    };
                    let Some(input) = picked.clone() else {
                        fail(i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا."));
                        return;
                    };
                    let Some(output) = output.clone() else {
                        fail(i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا."));
                        return;
                    };
                    let Some(engine) = engine.clone() else {
                        fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                        return;
                    };
                    if mode == Mode::Labels && specs.is_empty() {
                        fail(i18n::tr("Enter label specs, e.g. 1:r, 5:D.", "اكتب مواصفات التسمية، مثال 1:r, 5:D."));
                        return;
                    }
                    cancel_token.store(false, Ordering::Relaxed);
                    let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                    let work = cx.background_executor().spawn(async move {
                        match mode {
                            Mode::Metadata => update_metadata(&scoped, &input, &output, fields, password.as_deref()),
                            Mode::Labels => set_page_labels(&scoped, &input, &output, specs, password.as_deref()),
                        }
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
                                        Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Metadata & Labels", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                        Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Metadata & Labels", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
