use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{split_pdf, EngineHandle, SplitReport};
use crate::domain::error::AppError;
use crate::presentation::components::button::button;
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    EachPage,
    Grouped,
}

enum Status {
    Idle,
    Running,
    Done(SplitReport),
    Failed { message: String, details: Option<String> },
}

/// Split PDF tool: input, mode, output folder + naming template, async split.
pub struct SplitView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output_dir: Option<PathBuf>,
    mode: Mode,
    per_file_input: Entity<TextInput>,
    template_input: Entity<TextInput>,
    status: Status,
    task: Option<Task<()>>,
}

impl SplitView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output_dir: None,
            mode: Mode::EachPage,
            per_file_input: cx.new(|cx| TextInput::new_with(cx, "1", false, "1")),
            template_input: cx.new(|cx| TextInput::new_with(cx, "page-%d.pdf", false, "page-%d.pdf")),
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

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child("Choose a PDF, an output folder, then click Split."),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child("Splitting…")),
            Status::Done(report) => {
                let pages = report.input_pages.map(|n| format!(" ({n} pages)")).unwrap_or_default();
                panel = panel
                    .child(div().text_color(rgb(0x46a758)).child(format!("Split complete{}", pages)))
                    .child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("{} file(s) created", report.files.len())),
                    );
                for f in report.files.iter().take(10) {
                    panel = panel.child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(f.file_name().unwrap_or_default().to_string_lossy().into_owned()),
                    );
                }
                if report.files.len() > 10 {
                    panel = panel.child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("…and {} more", report.files.len() - 10)),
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

impl Render for SplitView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let dir_entity = cx.entity();
        let mode_each = cx.entity();
        let mode_grouped = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output_dir = self.output_dir.clone();
        let per_file_input = self.per_file_input.clone();
        let template_input = self.template_input.clone();
        let mode = self.mode;
        let running = matches!(self.status, Status::Running);

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-split", "Drop PDF file here", "or click here to browse", {
                    let e = browse_entity.clone();
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            e.update(cx, |v, cx| { v.set_picked(p); cx.notify(); });
                        }
                    }
                }))
            })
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
            .child(Self::label("Split mode"))
            .child(
                div().flex().flex_row().gap_3()
                    .child(button(
                        "split-mode-each",
                        "Every page",
                        mode == Mode::EachPage,
                        move |_, _, cx| {
                            mode_each.update(cx, |v, cx| {
                                v.mode = Mode::EachPage;
                                cx.notify();
                            });
                        },
                    ))
                    .child(button(
                        "split-mode-grouped",
                        "Grouped pages",
                        mode == Mode::Grouped,
                        move |_, _, cx| {
                            mode_grouped.update(cx, |v, cx| {
                                v.mode = Mode::Grouped;
                                cx.notify();
                            });
                        },
                    )),
            );

        if mode == Mode::Grouped {
            root = root
                .child(Self::label("Pages per file"))
                .child(div().max_w(px(160.0)).child(per_file_input.clone()));
        }

        root = root
            .child(Self::label("Output folder"))
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(button("split-outdir", "Choose Folder…", false, move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            dir_entity.update(cx, |v, cx| {
                                v.output_dir = Some(p);
                                cx.notify();
                            });
                        }
                    }))
                    .child(
                        div().text_color(rgb(Theme::text_muted()))
                            .child(output_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "No folder chosen".into())),
                    ),
            )
            .child(Self::label("File name pattern (%d = page number)"))
            .child(div().max_w(px(320.0)).child(template_input.clone()))
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button(
                        "split-run",
                        if running { "Splitting…" } else { "Split PDF" },
                        true,
                        move |_, _, cx| {
                            let per_file_text = per_file_input.read(cx).content().trim().to_string();
                            let template_text = template_input.read(cx).content().trim().to_string();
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
                            let Some(dir) = output_dir.clone() else {
                                fail("Choose an output folder first.".into());
                                return;
                            };
                            let Some(engine) = engine.clone() else {
                                fail(AppError::QpdfNotFound.user_message());
                                return;
                            };
                            let per_file = match mode {
                                Mode::EachPage => 1,
                                Mode::Grouped => {
                                    match per_file_text.parse::<u32>() {
                                        Ok(n) if n >= 1 => n,
                                        _ => {
                                            fail("Pages per file must be a whole number of at least 1.".into());
                                            return;
                                        }
                                    }
                                }
                            };
                            let template = template_text;
                            if template.is_empty() {
                                fail("Enter a file name pattern such as page-%d.pdf.".into());
                                return;
                            }
                            let work = cx.background_executor().spawn(async move {
                                split_pdf(engine.as_ref(), &input, &dir, per_file, &template)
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
            .child(self.status_panel());

        root
    }
}
