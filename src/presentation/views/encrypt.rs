use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{copy_encryption, encrypt_pdf, EncryptReport, EngineHandle};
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
    accessibility: bool,
    assemble: bool,
    modify_other: bool,
    cleartext_metadata: bool,
    copy_mode: bool,
    copy_source: Option<PathBuf>,
    copy_pw_input: Entity<TextInput>,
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
            accessibility: true,
            assemble: true,
            modify_other: true,
            cleartext_metadata: false,
            copy_mode: false,
            copy_source: None,
            copy_pw_input: cx.new(|cx| TextInput::new(cx, "Source file password (if any)", true)),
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

    fn permissions(&self) -> Permissions {
        Permissions {
            print: self.print,
            extract: self.extract,
            modify: self.modify,
            annotate: self.annotate,
            form: self.form,
            accessibility: self.accessibility,
            assemble: self.assemble,
            modify_other: self.modify_other,
            cleartext_metadata: self.cleartext_metadata,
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

    fn allow_row(entity: Entity<Self>, id: &str, label: &str, value: bool, apply: fn(&mut Self, bool)) -> gpui_kit::Div {
        div()
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(Self::label(label))
            .child(Self::seg(entity.clone(), format!("{id}-allow"), "Allow".into(), value, move |v| apply(v, true)))
            .child(Self::seg(entity, format!("{id}-deny"), "Disallow".into(), !value, move |v| apply(v, false)))
    }

    fn status_panel(&self) -> gpui_kit::Div {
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
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let user_input = self.user_input.clone();
        let confirm_input = self.confirm_input.clone();
        let owner_input = self.owner_input.clone();
        let permissions = self.permissions();
        let copy_mode = self.copy_mode;
        let copy_source = self.copy_source.clone();
        let copy_pw_input = self.copy_pw_input.clone();
        let src_entity = cx.entity();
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
            .child(Self::allow_row(cx.entity(), "enc-accessibility", "Accessibility extraction", self.accessibility, |v, b| v.accessibility = b))
            .child(Self::allow_row(cx.entity(), "enc-assemble", "Assemble document", self.assemble, |v, b| v.assemble = b))
            .child(Self::allow_row(cx.entity(), "enc-modother", "Other modifications", self.modify_other, |v, b| v.modify_other = b))
            .child(Self::allow_row(cx.entity(), "enc-cleartext", "Leave metadata unencrypted", self.cleartext_metadata, |v, b| v.cleartext_metadata = b))
            .child(div().flex().flex_row().gap_3().items_center().child(button("enc-copymode", if self.copy_mode { "Copy encryption from file: On" } else { "Copy encryption from file: Off" }, self.copy_mode, { let e = cx.entity(); move |_, _, cx| e.update(cx, |v, cx| { v.copy_mode = !v.copy_mode; cx.notify(); }) })))
            .when(self.copy_mode, |root| root.child(file_row("Source PDF (copy encryption from)", self.copy_source.as_ref(), "No source chosen", move |_, _, cx| { if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() { src_entity.update(cx, |v, cx| { v.copy_source = Some(p); cx.notify(); }); } })).child(div().max_w(px(320.0)).child(copy_pw_input.clone())))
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
                            let copy_pw = copy_pw_input.read(cx).content().to_string();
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
                            if copy_mode && copy_source.is_none() {
                                fail("Choose a source PDF to copy encryption from".into());
                                return;
                            }
                            let copy_source = copy_source.clone();
                            let permissions = permissions.clone();
                            let work = cx.background_executor().spawn(async move {
                                if copy_mode { copy_encryption(engine.as_ref(), &input, copy_source.as_ref().unwrap(), if copy_pw.is_empty() { None } else { Some(copy_pw) }, &output).map(|r| EncryptReport { output: r.output, warnings: vec![] }) } else { encrypt_pdf(engine.as_ref(), &input, &output, &user_pw, &owner_pw, permissions) }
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
