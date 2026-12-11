use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{copy_encryption, encrypt_pdf, EncryptReport, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::{ModifyLevel, Permissions, PrintLevel};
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
            user_input: cx.new(|cx| TextInput::new_localized(cx, "Password to open the file", "كلمة مرور فتح الملف", true)),
            confirm_input: cx.new(|cx| TextInput::new_localized(cx, "Repeat user password", "تأكيد كلمة المرور", true)),
            owner_input: cx.new(|cx| TextInput::new_localized(cx, "Password to change restrictions", "كلمة مرور تغيير القيود", true)),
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
            copy_pw_input: cx.new(|cx| TextInput::new_localized(cx, "Source file password (if any)", "كلمة مرور الملف المصدر (إن وُجدت)", true)),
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

    fn allow_row(entity: Entity<Self>, id: &str, label: String, value: bool, apply: fn(&mut Self, bool)) -> gpui_kit::Div {
        div()
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(Self::label(&label))
            .child(Self::seg(entity.clone(), format!("{id}-allow"), crate::presentation::i18n::tr("Allow", "سماح").into(), value, move |v| apply(v, true)))
            .child(Self::seg(entity, format!("{id}-deny"), crate::presentation::i18n::tr("Disallow", "منع").into(), !value, move |v| apply(v, false)))
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child("Sets AES-256 encryption on a copy — the original is never modified."),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Encrypting…", "جارٍ التشفير…"))),
            Status::Done(report) => {
                panel = panel
                    .child(div().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Encryption complete (AES-256)", "اكتمل التشفير (AES-256)")))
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
            div().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("Leave empty to open without a password.", "اتركه فارغًا لفتح الملف بلا كلمة مرور."))
        } else if user_len < 8 {
            div().text_sm().text_color(rgb(0xf5b83d)).child(crate::presentation::i18n::tr("Weak password — use at least 8 characters.", "كلمة مرور ضعيفة — استخدم 8 أحرف على الأقل."))
        } else {
            div().text_sm().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Password length OK.", "طول كلمة المرور كافٍ."))
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-encrypt", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
                    let e = entity.clone();
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            e.update(cx, |v, cx| { v.set_picked(p); cx.notify(); });
                        }
                    }
                }))
            })
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Input file", "الملف المدخل")))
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
            )
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Passwords", "كلمات المرور")))
            .child(Self::label(&crate::presentation::i18n::tr("User password (opens the file)", "كلمة مرور المستخدم (لفتح الملف)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(user_input.clone()))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(confirm_input.clone()))
            .child(strength)
            .child(Self::label(&crate::presentation::i18n::tr("Owner password (changes restrictions)", "كلمة مرور المالك (لتغيير القيود)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(owner_input.clone()))
            )
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Permissions", "الأذونات")))
            .child(Self::label(&crate::presentation::i18n::tr("Printing", "الطباعة")))
            .child(
                div().flex().flex_row().gap_3()
                    .child(Self::seg(cx.entity(), "enc-print-none".into(), crate::presentation::i18n::tr("Not allowed", "غير مسموح").into(), self.print == PrintLevel::None, |v| v.print = PrintLevel::None))
                    .child(Self::seg(cx.entity(), "enc-print-low".into(), crate::presentation::i18n::tr("Low quality", "جودة منخفضة").into(), self.print == PrintLevel::Low, |v| v.print = PrintLevel::Low))
                    .child(Self::seg(cx.entity(), "enc-print-full".into(), crate::presentation::i18n::tr("Full", "كاملة").into(), self.print == PrintLevel::Full, |v| v.print = PrintLevel::Full)),
            )
            .child(Self::label(&crate::presentation::i18n::tr("Editing", "التحرير")))
            .child(
                div().flex().flex_row().gap_3()
                    .child(Self::seg(cx.entity(), "enc-mod-none".into(), crate::presentation::i18n::tr("Not allowed", "غير مسموح").into(), self.modify == ModifyLevel::None, |v| v.modify = ModifyLevel::None))
                    .child(Self::seg(cx.entity(), "enc-mod-form".into(), crate::presentation::i18n::tr("Fill forms", "ملء النماذج").into(), self.modify == ModifyLevel::Form, |v| v.modify = ModifyLevel::Form))
                    .child(Self::seg(cx.entity(), "enc-mod-all".into(), crate::presentation::i18n::tr("Full editing", "تحرير كامل").into(), self.modify == ModifyLevel::All, |v| v.modify = ModifyLevel::All)),
            )
            .child(Self::allow_row(cx.entity(), "enc-extract", crate::presentation::i18n::tr("Copy text / extract content", "نسخ النص / الاستخراج"), self.extract, |v, b| v.extract = b))
            .child(Self::allow_row(cx.entity(), "enc-annotate", crate::presentation::i18n::tr("Add / edit annotations", "التعليقات التوضيحية"), self.annotate, |v, b| v.annotate = b))
            .child(Self::allow_row(cx.entity(), "enc-form", crate::presentation::i18n::tr("Fill form fields", "ملء حقول النماذج"), self.form, |v, b| v.form = b))
            .child(Self::allow_row(cx.entity(), "enc-accessibility", crate::presentation::i18n::tr("Accessibility extraction", "استخراج إمكانية الوصول"), self.accessibility, |v, b| v.accessibility = b))
            .child(Self::allow_row(cx.entity(), "enc-assemble", crate::presentation::i18n::tr("Assemble document", "تجميع المستند"), self.assemble, |v, b| v.assemble = b))
            .child(Self::allow_row(cx.entity(), "enc-modother", crate::presentation::i18n::tr("Other modifications", "تعديلات أخرى"), self.modify_other, |v, b| v.modify_other = b))
            .child(Self::allow_row(cx.entity(), "enc-cleartext", crate::presentation::i18n::tr("Leave metadata unencrypted", "ترك البيانات الوصفية غير مشفرة"), self.cleartext_metadata, |v, b| v.cleartext_metadata = b))
            )
            .child(div().flex().flex_row().gap_3().items_center().child(button("enc-copymode", if self.copy_mode { crate::presentation::i18n::tr("Copy encryption from file: On", "نسخ التشفير من ملف: مفعّل") } else { crate::presentation::i18n::tr("Copy encryption from file: Off", "نسخ التشفير من ملف: معطّل") }, self.copy_mode, { let e = cx.entity(); move |_, _, cx| e.update(cx, |v, cx| { v.copy_mode = !v.copy_mode; cx.notify(); }) })))
            .when(self.copy_mode, |root| root.child(file_row(&crate::presentation::i18n::tr("Source PDF (copy encryption from)", "PDF المصدر (نسخ التشفير منه)"), self.copy_source.as_ref(), crate::presentation::i18n::tr("No source chosen", "لم يتم اختيار مصدر"), move |_, _, cx| { if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() { src_entity.update(cx, |v, cx| { v.copy_source = Some(p); cx.notify(); }); } })).child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(copy_pw_input.clone())))
            .child(file_row(
                &crate::presentation::i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                &crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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
                    button_with_icon(
                        "encrypt-run",
                        Icon::new(IconName::Lock),
                        if running { crate::presentation::i18n::tr("Encrypting…", "جارٍ التشفير…") } else { crate::presentation::i18n::tr("Encrypt PDF", "تشفير PDF") },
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
                            if user_pw != confirm {
                                fail(crate::presentation::i18n::tr("User passwords do not match. Type the same password twice.", "كلمتا المرور غير متطابقتين. اكتبهما مرة أخرى.").into());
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
