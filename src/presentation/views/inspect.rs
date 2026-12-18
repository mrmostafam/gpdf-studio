use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, rgb, ClipboardItem, Context, Entity, Render, Task, Window};

use crate::application::{qdf_export, run_inspect, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::InspectKind;
use crate::presentation::components::button::{
    action_button, button_with_icon, segmented_group, segmented_option,
};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row_id, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card, status_error, status_idle,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Object,
    RawStream,
    FilteredStream,
    Pages,
    Xref,
    Linearization,
    Encryption,
    Qdf,
}

impl Mode {
    fn key(self) -> &'static str {
        match self {
            Self::Object => "obj",
            Self::RawStream => "raw",
            Self::FilteredStream => "flt",
            Self::Pages => "pages",
            Self::Xref => "xref",
            Self::Linearization => "lin",
            Self::Encryption => "enc",
            Self::Qdf => "qdf",
        }
    }

    fn label(self) -> String {
        match self {
            Self::Object => i18n::tr("Object", "كائن"),
            Self::RawStream => i18n::tr("Raw stream", "تدفق خام"),
            Self::FilteredStream => i18n::tr("Filtered stream", "تدفق مفلتر"),
            Self::Pages => i18n::tr("Pages", "الصفحات"),
            Self::Xref => i18n::tr("Xref", "جدول الإحالات"),
            Self::Linearization => i18n::tr("Linearization", "التهيئة للويب"),
            Self::Encryption => i18n::tr("Encryption", "التشفير"),
            Self::Qdf => i18n::tr("QDF export", "تصدير QDF"),
        }
    }

    fn needs_object(self) -> bool {
        matches!(self, Self::Object | Self::RawStream | Self::FilteredStream)
    }
}

enum Status {
    Idle,
    Running,
    Done { text: String, reveal: Option<PathBuf> },
    Failed { message: String, details: Option<String> },
}

/// Deep inspection tool: `--show-*` queries and QDF export, output as text.
pub struct InspectView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    password_input: Entity<TextInput>,
    object_input: Entity<TextInput>,
    mode: Mode,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

const MAX_LINES: usize = 150;

impl InspectView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output: None,
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Only for encrypted PDFs", "للمشفّرات فقط", true)),
            object_input: cx.new(|cx| TextInput::new_localized(cx, "Object id, e.g. 3,0 or trailer", "معرّف الكائن، مثال 3,0 أو trailer", false)),
            mode: Mode::Pages,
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
        crate::presentation::components::ui::replace_output(&mut self.output, &path, "qdf");
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn mode_button(entity: Entity<Self>, mode: Mode, selected: bool) -> impl IntoElement {
        segmented_option(
            format!("insp-mode-{}", mode.key()),
            mode.label(),
            selected,
            move |_, _, cx| {
                entity.update(cx, |v, cx| {
                    // Switching mode mid-run reset Running to Idle, letting a
                    // second run start over (and clobber) the in-flight one.
                    if matches!(v.status, Status::Running) {
                        return;
                    }
                    v.mode = mode;
                    v.status = Status::Idle;
                    cx.notify();
                });
            },
        )
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        match &self.status {
            Status::Idle => status_idle(i18n::tr(
                "Pick a PDF, choose a query, and run it. Output appears below.",
                "اختر ملف PDF واستعلامًا ثم شغّله. النتيجة تظهر بالأسفل.",
            )),
            Status::Running => {
                let entity = cx.entity();
                crate::presentation::components::ui::status_running_cancel(
                    i18n::tr("Running inspection…", "جارٍ التشغيل…"),
                    "inspect-cancel",
                    move |_, _, cx| {
                        entity.update(cx, |v, cx| {
                            v.cancel.store(true, Ordering::Relaxed);
                            cx.notify();
                        });
                    },
                )
            }
            Status::Done { text, reveal } => {
                let copy_text = text.clone();
                let card = section_card(i18n::tr("Inspection Output", "نتيجة الفحص"))
                    .child(
                        rtl_row()
                            .gap_2()
                            .items_center()
                            .child(button_with_icon(
                                "insp-copy",
                                Icon::new(IconName::Copy),
                                i18n::tr("Copy Output", "نسخ النتيجة"),
                                false,
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                                    crate::presentation::shell::toast(cx, 
                                        i18n::tr("Output copied to clipboard", "تم نسخ النتيجة"),
                                        true,
                                    );
                                },
                            ))
                            .when_some(reveal.clone(), |r, path| {
                                r.child(button_with_icon(
                                    "insp-reveal",
                                    Icon::new(IconName::ExternalLink),
                                    i18n::tr("Show in Folder", "عرض في المجلد"),
                                    false,
                                    move |_, _, _| crate::infrastructure::platform::reveal_path(&path),
                                ))
                            }),
                    );

                let mut code_box = div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(Theme::input_bg()))
                    .border_1()
                    .border_color(rgb(Theme::border()))
                    .flex()
                    .flex_col()
                    .gap_0p5();
                let total_lines = text.lines().count();
                if text.trim().is_empty() {
                    // An empty result (e.g. unknown object) must not read as
                    // a blank panel: say there was no output to show.
                    code_box = code_box.child(
                        div()
                            .text_xs()
                            .text_color(rgb(Theme::text_dim()))
                            .child(i18n::tr(
                                "No output returned for this query.",
                                "لم يُرجع هذا الاستعلام أي مخرجات.",
                            )),
                    );
                }
                for line in text.lines().take(MAX_LINES) {
                    code_box = code_box.child(
                        div()
                            .text_xs()
                            .text_color(rgb(Theme::text()))
                            .child(crate::presentation::components::ui::display_line(line)),
                    );
                }
                if total_lines > MAX_LINES {
                    code_box = code_box.child(
                        div()
                            .mt_1()
                            .text_xs()
                            .text_color(rgb(Theme::text_dim()))
                            .child(i18n::tr("… output truncated at 150 lines", "… تم اختصار المخرجات عند 150 سطرًا")),
                    );
                }
                card.child(code_box)
            }
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "insp",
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

impl Render for InspectView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let password_input = self.password_input.clone();
        let object_input = self.object_input.clone();
        let mode = self.mode;
        let running = matches!(self.status, Status::Running);

        let modes = [
            Mode::Pages,
            Mode::Xref,
            Mode::Linearization,
            Mode::Encryption,
            Mode::Object,
            Mode::RawStream,
            Mode::FilteredStream,
            Mode::Qdf,
        ];

        let mut mode_rows = div().flex().flex_col().gap_2();
        for chunk in modes.chunks(4) {
            let mut row = segmented_group();
            for m in chunk {
                row = row.child(Self::mode_button(cx.entity(), *m, *m == mode));
            }
            mode_rows = mode_rows.child(row);
        }

        let mut query_card = section_card(i18n::tr("Inspection Query", "استعلام الفحص"))
            .child(field_label(i18n::tr("Query type", "نوع الفحص")))
            .child(mode_rows)
            .child(field_label(i18n::tr(
                "Password (only if encrypted)",
                "كلمة المرور (للمشفّرات فقط)",
            )))
            .child(crate::presentation::components::ui::text_field(password_input.clone(), Theme::FIELD_STD));

        if mode.needs_object() {
            query_card = query_card
                .child(field_label(i18n::tr(
                    "Object id (e.g. 3,0 or trailer)",
                    "معرّف الكائن (مثال 3,0 أو trailer)",
                )))
                .child(crate::presentation::components::ui::text_field(object_input.clone(), Theme::FIELD_STD));
        }

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-inspect",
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
                    "insp-in",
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
                            v.output = None;
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            })
            .child(query_card);

        if mode == Mode::Qdf {
            root = root.child(file_row_id(
                "insp-qdf-out",
                i18n::tr("QDF output file", "ملف إخراج QDF"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("QDF PDF", &["pdf"])
                        .set_file_name("document.qdf.pdf")
                        .save_file()
                    {
                        out_entity.update(cx, |v, cx| {
                            v.output = Some(p);
                            cx.notify();
                        });
                    }
                },
            ));
        }

        root.child(
            rtl_row().gap_3().items_center().child(action_button(
                "inspect-run",
                Icon::new(IconName::FileSearch),
                if running {
                    i18n::tr("Running…", "جارٍ التشغيل…")
                } else if mode == Mode::Qdf {
                    i18n::tr("Export QDF", "تصدير QDF")
                } else {
                    i18n::tr("Run Inspection", "تشغيل الفحص")
                },
                running,
                move |_, _, cx| {
                    let password = password_input.read(cx).content().to_string();
                    let object_id = object_input.read(cx).content().trim().to_string();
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
                    let Some(engine) = engine.clone() else {
                        fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                        return;
                    };
                    let pw = if password.is_empty() { None } else { Some(password) };
                    cancel_token.store(false, Ordering::Relaxed);
                    let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                    let (reveal_out, work) = if mode == Mode::Qdf {
                        let Some(output) = output.clone() else {
                            fail(i18n::tr("Choose a QDF output file first.", "اختر ملف إخراج QDF أولًا."));
                            return;
                        };
                        let out_copy = output.clone();
                        (
                            Some(out_copy),
                            cx.background_executor().spawn(async move {
                                qdf_export(&scoped, &input, pw.as_deref(), &output)
                                    .map(|r| format!("Saved to {}\n\n{}", r.output.display(), r.preview))
                            }),
                        )
                    } else {
                        let kind = match mode {
                            Mode::Object | Mode::RawStream | Mode::FilteredStream => {
                                if object_id.is_empty() {
                                    fail(i18n::tr(
                                        "Enter an object id such as 3,0 or trailer.",
                                        "اكتب معرّف كائن مثل 3,0 أو trailer.",
                                    ));
                                    return;
                                }
                                match mode {
                                    Mode::Object => InspectKind::Object(object_id),
                                    Mode::RawStream => InspectKind::RawStream(object_id),
                                    _ => InspectKind::FilteredStream(object_id),
                                }
                            }
                            Mode::Pages => InspectKind::Pages,
                            Mode::Xref => InspectKind::Xref,
                            Mode::Linearization => InspectKind::Linearization,
                            Mode::Encryption => InspectKind::Encryption,
                            Mode::Qdf => unreachable!(),
                        };
                        (
                            None,
                            cx.background_executor().spawn(async move {
                                run_inspect(&scoped, &input, kind, pw.as_deref())
                            }),
                        )
                    };
                    let entity2 = entity.clone();
                    entity.update(cx, |v, cx| {
                        v.status = Status::Running;
                        v.show_details = false;
                        v.task = Some(cx.spawn(async move |_, cx| {
                            let result = work.await;
                            cx.update(|cx| {
                                entity2.update(cx, |v, cx| {
                                    v.status = match result {
                                        Ok(text) => Status::Done {
                                            text,
                                            reveal: reveal_out,
                                        },
                                        Err(e) => Status::Failed {
                                            message: i18n::shape_if_ar(&e.user_message()),
                                            details: e.details().map(str::to_owned),
                                        },
                                    };
                                    match &v.status {
                                        Status::Done { .. } => { crate::presentation::components::ui::record_history("Deep Inspect", v.picked.as_deref(), v.output.as_deref(), true); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                        Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Deep Inspect", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
