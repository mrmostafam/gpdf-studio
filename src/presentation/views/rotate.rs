use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{rotate_pdf, EngineHandle, RotateReport};
use crate::domain::error::AppError;
use crate::domain::page_range::PageRange;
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
    Done(RotateReport),
    Failed { message: String, details: Option<String> },
}

/// Rotate PDF tool: input, angle + direction, page range, output, async rotate.
pub struct RotateView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    angle: i32,
    clockwise: bool,
    range_input: Entity<TextInput>,
    status: Status,
    task: Option<Task<()>>,
}

impl RotateView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output: None,
            angle: 90,
            clockwise: true,
            range_input: cx.new(|cx| TextInput::new_localized(cx, "All pages (e.g. 1-3,5)", "كل الصفحات (مثال 1-3,5)", false)),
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

    fn angle_button(entity: Entity<Self>, degrees: i32, angle: i32) -> impl IntoElement {
        button(format!("rot-angle-{degrees}"), format!("{degrees}°"), degrees == angle, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.angle = degrees;
                cx.notify();
            });
        })
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr("Choose a PDF and output file, then click Rotate. The original is never modified.", "اختر PDF وملف إخراج ثم اضغط تدوير. الأصل لا يتغير أبدًا.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Rotating…", "جارٍ التدوير…"))),
            Status::Done(report) => {
                let pages = report.page_count.map(|n| format!(" ({n} pages)")).unwrap_or_default();
                panel
                    .child(div().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Rotation complete", "اكتمل التدوير")))
                    .child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("Rotated by {}° → {}{}", report.degrees, report.output.display(), pages)),
                    )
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

impl Render for RotateView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let dir_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let range_input = self.range_input.clone();
        let degrees = if self.clockwise { self.angle } else { -self.angle };
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-rotate", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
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
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Rotation", "التدوير")))
            .child(Self::label(&crate::presentation::i18n::tr("Rotation angle", "زاوية التدوير")))
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(Self::angle_button(cx.entity(), 90, self.angle))
                    .child(Self::angle_button(cx.entity(), 180, self.angle))
                    .child(Self::angle_button(cx.entity(), 270, self.angle))
                    .child(
                        button(
                            "rot-direction",
                            if self.clockwise { crate::presentation::i18n::tr("Clockwise", "مع عقارب الساعة") } else { crate::presentation::i18n::tr("Counter-clockwise", "عكس عقارب الساعة") },
                            false,
                            move |_, _, cx| {
                                dir_entity.update(cx, |v, cx| {
                                    v.clockwise = !v.clockwise;
                                    cx.notify();
                                });
                            },
                        ),
                    )
                    .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(format!("= {degrees:+}°"))),
            )
            .child(Self::label(&crate::presentation::i18n::tr("Pages to rotate (blank = all pages)", "الصفحات المراد تدويرها (فارغ = كل الصفحات)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(range_input.clone()))
            )
            .child(file_row(
                &crate::presentation::i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                &crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("rotated.pdf")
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
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "rotate-run",
                        Icon::new(IconName::RotateCw),
                        if running { crate::presentation::i18n::tr("Rotating…", "جارٍ التدوير…") } else { crate::presentation::i18n::tr("Rotate PDF", "تدوير PDF") },
                        true,
                        move |_, _, cx| {
                            let range_text = range_input.read(cx).content().trim().to_string();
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
                            let Some(output) = output.clone() else {
                                fail(crate::presentation::i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا.").into());
                                return;
                            };
                            let Some(engine) = engine.clone() else {
                                fail(AppError::QpdfNotFound.user_message());
                                return;
                            };
                            let pages = match PageRange::parse(&range_text) {
                                Ok(p) => p,
                                Err(e) => {
                                    fail(e.user_message());
                                    return;
                                }
                            };
                            let work = cx.background_executor().spawn(async move {
                                rotate_pdf(engine.as_ref(), &input, pages, degrees, &output)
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
