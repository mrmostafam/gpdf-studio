use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, MouseButton, Render, Task, Window};

use crate::application::{get_info_with_password, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::info::PdfInfo;
use crate::presentation::components::button::button;
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(PdfInfo),
    Failed { message: String, details: Option<String> },
}

/// PDF Information tool: pick a file, inspect it (async via background executor).
pub struct InfoView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    password_input: Entity<TextInput>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl InfoView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            password_input: cx.new(|cx| TextInput::new(cx, "Only needed for encrypted PDFs", true)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn row(label: &str, value: String) -> gpui_kit::Div {
        div()
            .flex()
            .flex_row()
            .gap_3()
            .py_1()
            .child(div().w(px(160.0)).text_color(rgb(Theme::text_muted())).child(label.to_string()))
            .child(div().text_color(rgb(Theme::text())).child(value))
    }

    fn format_size(bytes: u64) -> String {
        if bytes < 1024 {
            format!("{bytes} B")
        } else if bytes < 1024 * 1024 {
            format!("{:.1} KB", bytes as f64 / 1024.0)
        } else {
            format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
        }
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted())).child("Choose a PDF file, then click Inspect."),
            ),
            Status::Running => panel.child(
                div().text_color(rgb(Theme::text())).child("Inspecting…"),
            ),
            Status::Done(info) => {
                let yn = |b: Option<bool>| match b {
                    Some(true) => "Yes",
                    Some(false) => "No",
                    None => "Unknown",
                };
                panel = panel
                    .child(Self::row("Pages", info.page_count.map(|n| n.to_string()).unwrap_or_else(|| "—".into())))
                    .child(Self::row("PDF version", info.pdf_version.clone().unwrap_or_else(|| "—".into())))
                    .child(Self::row("Encrypted", if info.encrypted { "Yes" } else { "No" }.into()))
                    .when(info.capabilities.is_some(), |p| p.child(Self::row("Permissions", info.capabilities.clone().unwrap())))
                    .child(Self::row("Linearized", yn(info.linearized).into()))
                    .child(Self::row("File size", info.file_size.map(Self::format_size).unwrap_or_else(|| "—".into())));
                if info.encrypted && info.page_count.is_none() {
                    panel = panel.child(
                        div().mt_2().text_color(rgb(Theme::text_muted()))
                            .child("This file is password-protected; enter its password above and inspect again."),
                    );
                }
                panel
            }
            Status::Failed { message, details } => {
                panel = panel.child(div().text_color(rgb(0xe5484d)).child(message.clone()));
                if let Some(d) = details {
                    let entity = cx.entity();
                    let show = self.show_details;
                    panel = panel
                        .child(
                            div().mt_2().id("info-details-toggle").cursor_pointer()
                                .text_color(rgb(Theme::accent()))
                                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                                    entity.update(cx, |v, cx| {
                                        v.show_details = !show;
                                        cx.notify();
                                    });
                                })
                                .child(if show { "Hide details" } else { "Show details" }),
                        )
                        .when(show, |p| p.child(div().mt_2().text_sm().text_color(rgb(Theme::text_muted())).child(d.clone())));
                }
                panel
            }
        };
        panel
    }
}

impl Render for InfoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let password_input = self.password_input.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-info", "Drop PDF file here", "or click here to browse", {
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
            .child(div().text_sm().text_color(rgb(Theme::text_muted())).child("Password (only if the PDF is encrypted)"))
            .child(div().max_w(px(320.0)).child(password_input.clone()))
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button(
                        "inspect",
                        if running { "Inspecting…" } else { "Inspect PDF" },
                        true,
                        move |_, _, cx| {
                            let password = password_input.read(cx).content().to_string();
                            let Some(path) = picked.clone() else {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed {
                                        message: "Choose a PDF file first.".into(),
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
                                        details: AppError::QpdfNotFound.details().map(str::to_owned),
                                    };
                                    cx.notify();
                                });
                                return;
                            };
                            let work = cx.background_executor().spawn(async move {
                                get_info_with_password(engine.as_ref(), &path, Some(&password))
                            });
                            let entity2 = entity.clone();
                            entity.update(cx, |v, cx| {
                                v.status = Status::Running;
                                v.task = Some(cx.spawn(async move |_, cx| {
                                    let result = work.await;
                                    cx.update(|cx| {
                                        entity2.update(cx, |v, cx| {
                                            v.status = match result {
                                                Ok(info) => Status::Done(info),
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
            .child(self.status_panel(cx))
    }
}
