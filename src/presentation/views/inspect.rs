use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{qdf_export, run_inspect, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::InspectKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::components::button::{button, button_with_icon};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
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
    fn label(self) -> String {
        match self {
            Self::Object => crate::presentation::i18n::tr("Object", "كائن"),
            Self::RawStream => crate::presentation::i18n::tr("Raw stream", "تدفق خام"),
            Self::FilteredStream => crate::presentation::i18n::tr("Filtered stream", "تدفق مفلتر"),
            Self::Pages => crate::presentation::i18n::tr("Pages", "الصفحات"),
            Self::Xref => crate::presentation::i18n::tr("Xref", "جدول الإحالات"),
            Self::Linearization => crate::presentation::i18n::tr("Linearization", "التهيئة للويب"),
            Self::Encryption => crate::presentation::i18n::tr("Encryption", "التشفير"),
            Self::Qdf => crate::presentation::i18n::tr("QDF export", "تصدير QDF"),
        }
    }

    fn needs_object(self) -> bool {
        matches!(self, Self::Object | Self::RawStream | Self::FilteredStream)
    }
}

enum Status {
    Idle,
    Running,
    Done(String),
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
    status: Status,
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

    fn mode_button(entity: Entity<Self>, mode: Mode, selected: bool) -> impl IntoElement {
        button(format!("insp-mode-{}", mode.label()), mode.label(), selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.mode = mode;
                v.status = Status::Idle;
                cx.notify();
            });
        })
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr("Pick a PDF, choose a query, and run it. Output appears below.", "اختر PDF واستعلامًا ثم شغّله. النتيجة تظهر بالأسفل.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Running…", "جارٍ التشغيل…"))),
            Status::Done(text) => {
                let mut lines = text.lines();
                for line in lines.by_ref().take(MAX_LINES) {
                    panel = panel.child(
                        div().text_xs().text_color(rgb(Theme::text())).child(line.to_string()),
                    );
                }
                panel
            }
            Status::Failed { message, details } => {
                panel = panel.child(div().text_color(rgb(0xe5484d)).child(message.clone()));
                if let Some(d) = details {
                    panel = panel.child(
                        div().mt_2().text_sm().text_color(rgb(Theme::text_muted())).child(d.clone()),
                    );
                }
                panel
            }
        };
        panel
    }
}

impl Render for InspectView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let password_input = self.password_input.clone();
        let object_input = self.object_input.clone();
        let mode = self.mode;
        let running = matches!(self.status, Status::Running);

        let modes = [
            Mode::Object,
            Mode::RawStream,
            Mode::FilteredStream,
            Mode::Pages,
            Mode::Xref,
            Mode::Linearization,
            Mode::Encryption,
            Mode::Qdf,
        ];
        let mut mode_rows = div().flex().flex_col().gap_2();
        for chunk in modes.chunks(4) {
            let mut row = div().flex().flex_row().gap_2();
            for m in chunk {
                row = row.child(Self::mode_button(cx.entity(), *m, *m == mode));
            }
            mode_rows = mode_rows.child(row);
        }

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-inspect", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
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
            .child(Self::label(&crate::presentation::i18n::tr("Password (only if encrypted)", "كلمة المرور (للمشفّرات فقط)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(password_input.clone()))
            .child(Self::label(&crate::presentation::i18n::tr("Inspection", "الفحص")))
            .child(mode_rows);

        if mode.needs_object() {
            root = root
                .child(Self::label(&crate::presentation::i18n::tr("Object id (e.g. 3,0 or trailer)", "معرّف الكائن (مثال 3,0 أو trailer)")))
                .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(object_input.clone()));
        }
        if mode == Mode::Qdf {
            root = root.child(file_row(
                &crate::presentation::i18n::tr("QDF output file", "ملف إخراج QDF"),
                self.output.as_ref(),
                crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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

        root = root
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "inspect-run",
                        Icon::new(IconName::FileSearch),
                        if running {
                            crate::presentation::i18n::tr("Running…", "جارٍ التشغيل…")
                        } else if mode == Mode::Qdf {
                            crate::presentation::i18n::tr("Export QDF", "تصدير QDF")
                        } else {
                            crate::presentation::i18n::tr("Run Inspection", "تشغيل الفحص")
                        },
                        true,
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
                                fail(crate::presentation::i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا.").into());
                                return;
                            };
                            let Some(engine) = engine.clone() else {
                                fail(AppError::QpdfNotFound.user_message());
                                return;
                            };
                            let pw = if password.is_empty() { None } else { Some(password) };
                            let work = if mode == Mode::Qdf {
                                let Some(output) = output.clone() else {
                                    fail(crate::presentation::i18n::tr("Choose a QDF output file first.", "اختر ملف إخراج QDF أولًا.").into());
                                    return;
                                };
                                cx.background_executor().spawn(async move {
                                    qdf_export(engine.as_ref(), &input, pw.as_deref(), &output)
                                        .map(|r| format!("Saved to {}\n\n{}", r.output.display(), r.preview))
                                })
                            } else {
                                let kind = match mode {
                                    Mode::Object | Mode::RawStream | Mode::FilteredStream => {
                                        if object_id.is_empty() {
                                            fail(crate::presentation::i18n::tr("Enter an object id such as 3,0 or trailer.", "اكتب معرّف كائن مثل 3,0 أو trailer.").into());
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
                                cx.background_executor().spawn(async move {
                                    run_inspect(engine.as_ref(), &input, kind, pw.as_deref())
                                })
                            };
                            let entity2 = entity.clone();
                            entity.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        entity2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(text) => Status::Done(text),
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
            .child(self.status_panel());

        root
    }
}
