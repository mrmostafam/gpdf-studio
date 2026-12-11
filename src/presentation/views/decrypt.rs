use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{decrypt_pdf, DecryptReport, EngineHandle};
use crate::domain::error::AppError;
use crate::presentation::components::button::button;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(DecryptReport),
    Failed { message: String, details: Option<String> },
}

/// Decrypt PDF tool: remove a known password into a separate copy.
pub struct DecryptView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    password_input: Entity<TextInput>,
    remove_restrictions: bool,
    status: Status,
    task: Option<Task<()>>,
}

impl DecryptView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output: None,
            password_input: cx.new(|cx| TextInput::new(cx, "File password", true)),
            remove_restrictions: false,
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

    fn default_output_name(picked: &Option<PathBuf>) -> String {
        match picked {
            Some(p) => {
                let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "decrypted".into());
                format!("{stem}-decrypted.pdf")
            }
            None => "decrypted.pdf".into(),
        }
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child("Creates an unprotected copy. The original file is never changed. Only decrypt files you are authorized to open."),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child("Decrypting…")),
            Status::Done(report) => panel
                .child(div().text_color(rgb(0x46a758)).child("Decryption complete"))
                .child(
                    div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                        .child(format!("Saved to {}", report.output.display())),
                ),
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

impl Render for DecryptView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let picked_for_out = self.picked.clone();
        let output = self.output.clone();
        let password_input = self.password_input.clone();
        let remove_restrictions = self.remove_restrictions;
        let rr_entity = cx.entity();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
            .child(file_row(
                "Encrypted PDF file",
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
            .child(Self::label("Password"))
            .child(div().max_w(px(320.0)).child(password_input.clone()))
            .child(div().flex().flex_row().gap_3().items_center().child(Self::label("Also remove restrictions from signed files")).child(button("decrypt-rr", if self.remove_restrictions { "On" } else { "Off" }, self.remove_restrictions, move |_, _, cx| { rr_entity.update(cx, |v, cx| { v.remove_restrictions = !v.remove_restrictions; cx.notify(); }); })))
            .child(file_row(
                "Output file",
                self.output.as_ref(),
                "No output chosen",
                move |_, _, cx| {
                    let name = Self::default_output_name(&picked_for_out);
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name(name)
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
                        "decrypt-run",
                        if running { "Decrypting…" } else { "Decrypt PDF" },
                        true,
                        move |_, _, cx| {
                            let password = password_input.read(cx).content().to_string();
                            let mut fail = |msg: String| {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(input) = picked.clone() else {
                                fail("Choose an encrypted PDF file first.".into());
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
                            if password.is_empty() {
                                fail("Enter the file's password.".into());
                                return;
                            }
                            let work = cx.background_executor().spawn(async move {
                                decrypt_pdf(engine.as_ref(), &input, &password, remove_restrictions, &output)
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
