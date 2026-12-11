use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Render, Task, Window};

use crate::application::{validate, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::validate::{ValidationReport, ValidationStatus};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::components::button::{button, button_with_icon};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::file_row;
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
    status: Status,
    task: Option<Task<()>>,
}

const MAX_LINES: usize = 40;

impl ValidateView {
    pub fn new(engine: EngineHandle) -> Self {
        Self { engine, picked: None, status: Status::Idle, task: None }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("Choose a PDF file, then click Validate.", "اختر ملف PDF ثم اضغط تحقق.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Validating…", "جارٍ التحقق…"))),
            Status::Done(report) => {
                let (color, heading) = match report.status {
                    ValidationStatus::Clean => (0x46a758, ValidationStatus::Clean.label()),
                    ValidationStatus::Warnings => (0xf5b83d, ValidationStatus::Warnings.label()),
                    ValidationStatus::Errors => (0xe5484d, ValidationStatus::Errors.label()),
                };
                panel = panel.child(div().text_color(rgb(color)).child(heading));
                for line in report.messages.iter().take(MAX_LINES) {
                    panel = panel.child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(line.clone()),
                    );
                }
                if report.messages.len() > MAX_LINES {
                    panel = panel.child(
                        div().mt_2().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("…and {} more lines", report.messages.len() - MAX_LINES)),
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

impl Render for ValidateView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-validate", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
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
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "validate",
                        Icon::new(IconName::ShieldCheck),
                        if running { crate::presentation::i18n::tr("Validating…", "جارٍ التحقق…") } else { crate::presentation::i18n::tr("Validate PDF", "التحقق من PDF") },
                        true,
                        move |_, _, cx| {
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
                                        details: None,
                                    };
                                    cx.notify();
                                });
                                return;
                            };
                            let work = cx.background_executor().spawn(async move {
                                validate(engine.as_ref(), &path)
                            });
                            let entity2 = entity.clone();
                            entity.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        entity2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(report) => Status::Done(report),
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
            .child(self.status_panel())
    }
}
