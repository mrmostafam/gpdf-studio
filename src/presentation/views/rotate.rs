use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{rotate_pdf, EngineHandle, RotateReport};
use crate::domain::error::AppError;
use crate::domain::page_range::PageRange;
use crate::presentation::components::button::button;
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
            range_input: cx.new(|cx| TextInput::new(cx, "All pages (e.g. 1-3,5)", false)),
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
                    .child("Choose a PDF and output file, then click Rotate. The original is never modified."),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child("Rotating…")),
            Status::Done(report) => {
                let pages = report.page_count.map(|n| format!(" ({n} pages)")).unwrap_or_default();
                panel
                    .child(div().text_color(rgb(0x46a758)).child("Rotation complete"))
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
            .child(Self::label("Rotation angle"))
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(Self::angle_button(cx.entity(), 90, self.angle))
                    .child(Self::angle_button(cx.entity(), 180, self.angle))
                    .child(Self::angle_button(cx.entity(), 270, self.angle))
                    .child(
                        button(
                            "rot-direction",
                            if self.clockwise { "Clockwise" } else { "Counter-clockwise" },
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
            .child(Self::label("Pages to rotate (blank = all pages)"))
            .child(div().max_w(px(320.0)).child(range_input.clone()))
            .child(file_row(
                "Output file",
                self.output.as_ref(),
                "No output chosen",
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
                    button(
                        "rotate-run",
                        if running { "Rotating…" } else { "Rotate PDF" },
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
                                fail("Choose a PDF file first.".into());
                                return;
                            };
                            let Some(output) = output.clone() else {
                                fail("Choose an output file first.".into());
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
                                            match &v.status { Status::Done(_) => crate::presentation::shell::toast("Operation completed successfully", true), Status::Failed { message, .. } => crate::presentation::shell::toast(message.clone(), false), _ => {} }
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
