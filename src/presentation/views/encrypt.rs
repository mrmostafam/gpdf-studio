use std::path::PathBuf;

use gpui::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{encrypt_pdf, EncryptReport, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::{ModifyLevel, Permissions, PrintLevel};
use crate::presentation::components::button::button;
use crate::presentation::components::file_row::file_row;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(EncryptReport),
    Failed { message: String, details: Option<String> },
}

/// Encrypt PDF tool: AES-256 via the engine `@argfile` path (never argv).
pub struct EncryptView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    user_input: Entity<TextInput>,
    confirm_input: Entity<TextInput>,
    owner_input: Entity<TextInput>,
    print: PrintLevel,
    modify: ModifyLevel,
    extract: bool,
    annotate: bool,
    form: bool,
    status: Status,
    task: Option<Task<()>>,
}

impl EncryptView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output: None,
            user_input: cx.new(|cx| TextInput::new(cx, "Password to open the file", true)),
            confirm_input: cx.new(|cx| TextInput::new(cx, "Repeat user password", true)),
            owner_input: cx.new(|cx| TextInput::new(cx, "Password to change restrictions", true)),
            print: PrintLevel::Full,
            modify: ModifyLevel::All,
            extract: true,
            annotate: true,
            form: true,
            status: Status::Idle,
            task: None,
        }
    }

    fn label(text: &str) -> gpui::Div {
        div().text_sm().text_color(rgb(Theme::text_muted())).child(text.to_string())
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            print: self.print,
            extract: self.extract,
            modify: self.modify,
            annotate: self.annotate,
            form: self.form,
        }
    }

    fn seg(
        entity: Entity<Self>,
        id: String,
        label: String,
        selected: bool,
        apply: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        button(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                apply(v);
                cx.notify();
            });
        })
    }

    fn allow_row(entity: Entity<Self>, id: &str, label: &str, value: bool, apply: fn(&mut Self, bool)) -> gpui::Div {
        div()
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(Self::label(label))
            .child(Self::seg(entity.clone(), format!("{id}-allow"), "Allow".into(), value, move |v| apply(v, true)))
            .child(Self::seg(entity, format!("{id}-deny"), "Disallow".into(), !value, move |v| apply(v, false)))
    }

    fn status_panel(&self) -> gpui::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child("Sets AES-256 encryption on a copy — the original is never modified."),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child("Encrypting…")),
            Status::Done(report) => {
                panel = panel
                    .child(div().text_color(rgb(0x46a758)).child("Encryption complete (AES-256)"))
                    .child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("Saved to {}", report.output.display())),
                    );
                for w in &report.warnings {
                    panel = panel.child(
                        div().mt_1().text_sm().text_color(rgb(0xf5b83d)).child(format!("Warning: {w}")),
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

impl Render for EncryptView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let drop_entity = cx.entity();
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let user_input = self.user_input.clone();
        let confirm_input = self.confirm_input.clone();
        let owner_input = self.owner_input.clone();
        let permissions = self.permissions();
        let user_len = self.user_input.read(cx).content().chars().count();
        let running = matches!(self.status, Status::Running);

        let strength = if user_len == 0 {
            div().text_sm().text_color(rgb(Theme::text_muted())).child("Leave empty to open without a password.")
        } else if user_len < 8 {
            div().text_sm().text_color(rgb(0xf5b83d)).child("Weak password — use at least 8 characters.")
        } else {
            div().text_sm().text_color(rgb(0x46a758)).child("Password length OK.")
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .max_w(px(640.0))
            .on_drop::<gpui::ExternalPaths>(move |paths, _, cx| {
                if let Some(p) = crate::presentation::components::drop::pdf_paths(paths).into_iter().next() {
                    drop_entity.update(cx, |v, cx| { v.picked = Some(p); v.status = Status::Idle; cx.notify(); });
                }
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
            .child(Self::label("User password (opens the file)"))
            .child(div().max_w(px(320.0)).child(user_input.clone()))
            .child(div().max_w(px(320.0)).child(confirm_input.clone()))
            .child(strength)
            .child(Self::label("Owner password (changes restrictions)"))
            .child(div().max_w(px(320.0)).child(owner_input.clone()))
            .child(Self::label("Printing"))
            .child(
                div().flex().flex_row().gap_3()
                    .child(Self::seg(cx.entity(), "enc-print-none".into(), "Not allowed".into(), self.print == PrintLevel::None, |v| v.print = PrintLevel::None))
                    .child(Self::seg(cx.entity(), "enc-print-low".into(), "Low quality".into(), self.print == PrintLevel::Low, |v| v.print = PrintLevel::Low))
                    .child(Self::seg(cx.entity(), "enc-print-full".into(), "Full".into(), self.print == PrintLevel::Full, |v| v.print = PrintLevel::Full)),
            )
            .child(Self::label("Editing"))
            .child(
                div().flex().flex_row().gap_3()
                    .child(Self::seg(cx.entity(), "enc-mod-none".into(), "Not allowed".into(), self.modify == ModifyLevel::None, |v| v.modify = ModifyLevel::None))
                    .child(Self::seg(cx.entity(), "enc-mod-form".into(), "Fill forms".into(), self.modify == ModifyLevel::Form, |v| v.modify = ModifyLevel::Form))
                    .child(Self::seg(cx.entity(), "enc-mod-all".into(), "Full editing".into(), self.modify == ModifyLevel::All, |v| v.modify = ModifyLevel::All)),
            )
            .child(Self::allow_row(cx.entity(), "enc-extract", "Copy text / extract content", self.extract, |v, b| v.extract = b))
            .child(Self::allow_row(cx.entity(), "enc-annotate", "Add / edit annotations", self.annotate, |v, b| v.annotate = b))
            .child(Self::allow_row(cx.entity(), "enc-form", "Fill form fields", self.form, |v, b| v.form = b))
            .child(file_row(
                "Output file",
                self.output.as_ref(),
                "No output chosen",
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("encrypted.pdf")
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
                        "encrypt-run",
                        if running { "Encrypting…" } else { "Encrypt PDF" },
                        true,
                        move |_, _, cx| {
                            let user_pw = user_input.read(cx).content().to_string();
                            let confirm = confirm_input.read(cx).content().to_string();
                            let owner_pw = owner_input.read(cx).content().to_string();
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
                            if user_pw != confirm {
                                fail("User passwords do not match. Type the same password twice.".into());
                                return;
                            }
                            let permissions = permissions.clone();
                            let work = cx.background_executor().spawn(async move {
                                encrypt_pdf(engine.as_ref(), &input, &output, &user_pw, &owner_pw, permissions)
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
