use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{copy_encryption, encrypt_pdf, EncryptReport, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::{ModifyLevel, Permissions, PrintLevel};
use crate::presentation::components::button::{
    action_button, segmented_group, segmented_option, toggle_switch,
};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, file_row_id, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

type Status = crate::presentation::components::ui::RunState<EncryptReport>;

/// Encrypt PDF tool: AES-256 via the engine `@argfile` path (never argv).
pub struct EncryptView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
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
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl EncryptView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let saved = crate::presentation::components::ui::last_options("encrypt");
        let get = |k: &str| saved.as_ref().and_then(|v| v.get(k));
        let get_bool = |k: &str, default: bool| get(k).and_then(|v| v.as_bool()).unwrap_or(default);
        let saved_perms = Permissions {
            print: match get("print").and_then(|v| v.as_str()) {
                Some("None") => PrintLevel::None,
                Some("Low") => PrintLevel::Low,
                _ => PrintLevel::Full,
            },
            modify: match get("modify").and_then(|v| v.as_str()) {
                Some("None") => ModifyLevel::None,
                Some("Assembly") => ModifyLevel::Assembly,
                Some("Form") => ModifyLevel::Form,
                Some("Annotate") => ModifyLevel::Annotate,
                _ => ModifyLevel::All,
            },
            extract: get_bool("extract", true),
            annotate: get_bool("annotate", true),
            form: get_bool("form", true),
            accessibility: get_bool("accessibility", true),
            assemble: get_bool("assemble", true),
            modify_other: get_bool("modify_other", true),
            cleartext_metadata: get_bool("cleartext_metadata", false),
        };
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            output: None,
            user_input: cx.new(|cx| TextInput::new_localized(cx, "Password to open the file", "كلمة مرور فتح الملف", true)),
            confirm_input: cx.new(|cx| TextInput::new_localized(cx, "Repeat user password", "تأكيد كلمة المرور", true)),
            owner_input: cx.new(|cx| TextInput::new_localized(cx, "Password to change restrictions", "كلمة مرور تغيير القيود", true)),
            print: saved_perms.print,
            modify: saved_perms.modify,
            extract: saved_perms.extract,
            annotate: saved_perms.annotate,
            form: saved_perms.form,
            accessibility: saved_perms.accessibility,
            assemble: saved_perms.assemble,
            modify_other: saved_perms.modify_other,
            cleartext_metadata: saved_perms.cleartext_metadata,
            copy_mode: false,
            copy_source: None,
            copy_pw_input: cx.new(|cx| TextInput::new_localized(cx, "Source file password (if any)", "كلمة مرور الملف المصدر (إن وُجدت)", true)),
            cancel: Arc::new(AtomicBool::new(false)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        // Change… replaces the primary input (and drops batch extras);
        // `add_files` alone would append it to the old batch instead.
        if self.status.is_running() {
            return;
        }
        crate::presentation::components::ui::clear_primary(&mut self.picked, &mut self.extra_files, &mut self.output);
        self.add_files(vec![path]);
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if self.status.is_running() {
            return;
        }
        for path in files {
            if self.picked.is_none() {
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "encrypted");
                self.picked = Some(path);
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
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

    fn apply_permissions(&mut self, p: Permissions) {
        self.print = p.print;
        self.modify = p.modify;
        self.extract = p.extract;
        self.annotate = p.annotate;
        self.form = p.form;
        self.accessibility = p.accessibility;
        self.assemble = p.assemble;
        self.modify_other = p.modify_other;
        self.cleartext_metadata = p.cleartext_metadata;
    }

    fn seg(
        entity: Entity<Self>,
        id: String,
        label: String,
        selected: bool,
        apply: impl Fn(&mut Self) + 'static,
    ) -> impl IntoElement {
        segmented_option(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                apply(v);
                cx.notify();
            });
        })
    }

    fn perm_switch(
        entity: Entity<Self>,
        id: &str,
        label: String,
        value: bool,
        apply: fn(&mut Self, bool),
    ) -> impl IntoElement {
        toggle_switch(id.to_string(), label, value, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                apply(v, !value);
                cx.notify();
            });
        })
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let entity = cx.entity();
        let cancel_token = self.cancel.clone();
        let cancel_entity = entity.clone();
        let toggle_entity = entity.clone();
        let show = self.show_details;
        let has_details = matches!(self.status, Status::Failed { details: Some(_), .. });
        crate::presentation::components::ui::run_status_panel(
            &self.status,
            "enc",
            &i18n::tr("Sets AES-256 encryption on a copy — the original is never modified.", "يُنشئ نسخة مشفرة بتقنية AES-256 — الأصل لا يتغير أبدًا."),
            &i18n::tr("Encrypting PDF…", "جارٍ تشفير PDF…"),
            Some(("encrypt-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let extra: Vec<String> = report.warnings.iter().map(|w| i18n::shape_if_ar(&format!("{}: {w}", i18n::tr("Warning", "تنبيه")))).collect();
                (i18n::tr("Encryption complete (AES-256)", "اكتمل التشفير (AES-256)"), report.output.display().to_string(), Some(report.output.clone()), extra)
            },
            show,
            if has_details {
                Some(Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                    toggle_entity.update(cx, |v, cx| {
                        v.show_details = !show;
                        cx.notify();
                    });
                }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)
            } else {
                None
            },
        )
    }
}

impl Render for EncryptView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let copy_toggle_entity = cx.entity();
        let src_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let output = self.output.clone();
        let user_input = self.user_input.clone();
        let confirm_input = self.confirm_input.clone();
        let owner_input = self.owner_input.clone();
        let permissions = self.permissions();
        let copy_mode = self.copy_mode;
        let copy_source = self.copy_source.clone();
        let copy_pw_input = self.copy_pw_input.clone();
        let user_len = self.user_input.read(cx).content().chars().count();
        let running = self.status.is_running();
        let is_ar = i18n::is_ar();

        let strength = if user_len == 0 {
            div()
                .text_xs()
                .text_color(rgb(Theme::text_muted()))
                .child(i18n::tr("Leave empty to allow opening without a password.", "اتركه فارغًا لفتح الملف بلا كلمة مرور."))
        } else if user_len < 8 {
            div()
                .text_xs()
                .text_color(rgb(Theme::warning()))
                .child(i18n::tr("Weak password — use at least 8 characters.", "كلمة مرور ضعيفة — استخدم 8 أحرف على الأقل."))
        } else {
            div()
                .text_xs()
                .text_color(rgb(Theme::success()))
                .child(i18n::tr("Password length OK.", "طول كلمة المرور كافٍ."))
        };

        let mut root = div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-encrypt",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = entity.clone();
                        move |_, _, cx| {
                            if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                                e.update(cx, |v, cx| {
                                    v.set_picked(p);
                                    cx.notify();
                                });
                            }
                        }
                    },
                ))
            })
            .when_some(self.picked.as_ref(), |c, path| {
                c.child(picked_file_card(
                    "enc-in",
                    i18n::tr("Input PDF", "ملف PDF المدخل"),
                    path,
                    running,
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            browse_entity.update(cx, |v, cx| {
                                v.set_picked(p);
                                cx.notify();
                            });
                        }
                    },
                    move |_, _, cx| {
                        clear_entity.update(cx, |v, cx| {
                            crate::presentation::components::ui::clear_primary(&mut v.picked, &mut v.extra_files, &mut v.output);
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            })
            .child(
                Theme::panel().child(toggle_switch(
                    "enc-copymode",
                    i18n::tr("Copy encryption settings from another PDF", "نسخ إعدادات التشفير من ملف PDF آخر"),
                    copy_mode,
                    move |_, _, cx| {
                        copy_toggle_entity.update(cx, |v, cx| {
                            v.copy_mode = !v.copy_mode;
                            cx.notify();
                        });
                    },
                )),
            );

        if copy_mode {
            root = root.child(
                section_card(i18n::tr("Source Encryption", "تشفير المصدر"))
                    .child(file_row_id(
                        "enc-copy-src",
                        i18n::tr("Source PDF (copy encryption from)", "PDF المصدر (نسخ التشفير منه)"),
                        self.copy_source.as_ref(),
                        i18n::tr("No source chosen", "لم يتم اختيار مصدر"),
                        move |_, _, cx| {
                            if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                                src_entity.update(cx, |v, cx| {
                                    v.copy_source = Some(p);
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .child(field_label(i18n::tr("Source file password (if encrypted)", "كلمة مرور المصدر (إن وُجدت)")))
                    .child(crate::presentation::components::ui::text_field(copy_pw_input.clone(), Theme::FIELD_STD)),
            );
        } else {
            root = root
                .child(
                    section_card(i18n::tr("Passwords", "كلمات المرور"))
                        .child(field_label(i18n::tr("User password (opens the file)", "كلمة مرور المستخدم (لفتح الملف)")))
                        .child(crate::presentation::components::ui::text_field(user_input.clone(), Theme::FIELD_STD))
                        .child(crate::presentation::components::ui::text_field(confirm_input.clone(), Theme::FIELD_STD))
                        .child(strength)
                        .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
                        .child(field_label(i18n::tr("Owner password (changes restrictions)", "كلمة مرور المالك (لتغيير القيود)")))
                        .child(crate::presentation::components::ui::text_field(owner_input.clone(), Theme::FIELD_STD)),
                )
                .child(
                    section_card(i18n::tr("Permissions", "الأذونات"))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .when(is_ar, |d| d.items_end())
                                .child(field_label(i18n::tr("Preset", "إعداد مسبق")))
                                .child(
                                    segmented_group()
                                        .child(Self::seg(cx.entity(), "enc-preset-full".into(), i18n::tr("Full access", "وصول كامل"), permissions == Permissions::preset_full(), |v| v.apply_permissions(Permissions::preset_full())))
                                        .child(Self::seg(cx.entity(), "enc-preset-edit".into(), i18n::tr("Restrict editing", "تقييد التحرير"), permissions == Permissions::preset_restrict_editing(), |v| v.apply_permissions(Permissions::preset_restrict_editing())))
                                        .child(Self::seg(cx.entity(), "enc-preset-copy".into(), i18n::tr("Restrict copy & print", "تقييد النسخ والطباعة"), permissions == Permissions::preset_restrict_copy(), |v| v.apply_permissions(Permissions::preset_restrict_copy()))),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .when(is_ar, |d| d.items_end())
                                .child(field_label(i18n::tr("Printing", "الطباعة")))
                                .child(
                                    segmented_group()
                                        .child(Self::seg(cx.entity(), "enc-print-none".into(), i18n::tr("Not allowed", "غير مسموح"), self.print == PrintLevel::None, |v| v.print = PrintLevel::None))
                                        .child(Self::seg(cx.entity(), "enc-print-low".into(), i18n::tr("Low quality", "جودة منخفضة"), self.print == PrintLevel::Low, |v| v.print = PrintLevel::Low))
                                        .child(Self::seg(cx.entity(), "enc-print-full".into(), i18n::tr("Full", "كاملة"), self.print == PrintLevel::Full, |v| v.print = PrintLevel::Full)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .when(is_ar, |d| d.items_end())
                                .child(field_label(i18n::tr("Editing", "التحرير")))
                                .child(
                                    segmented_group()
                                        .child(Self::seg(cx.entity(), "enc-mod-none".into(), i18n::tr("Not allowed", "غير مسموح"), self.modify == ModifyLevel::None, |v| v.modify = ModifyLevel::None))
                                        .child(Self::seg(cx.entity(), "enc-mod-form".into(), i18n::tr("Fill forms", "ملء النماذج"), self.modify == ModifyLevel::Form, |v| v.modify = ModifyLevel::Form))
                                        .child(Self::seg(cx.entity(), "enc-mod-all".into(), i18n::tr("Full editing", "تحرير كامل"), self.modify == ModifyLevel::All, |v| v.modify = ModifyLevel::All)),
                                ),
                        )
                        .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
                        .child(Self::perm_switch(cx.entity(), "enc-extract", i18n::tr("Copy text / extract content", "نسخ النص / الاستخراج"), self.extract, |v, b| v.extract = b))
                        .child(Self::perm_switch(cx.entity(), "enc-annotate", i18n::tr("Add / edit annotations", "إضافة / تعديل التعليقات"), self.annotate, |v, b| v.annotate = b))
                        .child(Self::perm_switch(cx.entity(), "enc-form", i18n::tr("Fill form fields", "ملء حقول النماذج"), self.form, |v, b| v.form = b))
                        .child(Self::perm_switch(cx.entity(), "enc-accessibility", i18n::tr("Accessibility extraction", "استخراج إمكانية الوصول"), self.accessibility, |v, b| v.accessibility = b))
                        .child(Self::perm_switch(cx.entity(), "enc-assemble", i18n::tr("Assemble document", "تجميع المستند"), self.assemble, |v, b| v.assemble = b))
                        .child(Self::perm_switch(cx.entity(), "enc-modother", i18n::tr("Other modifications", "تعديلات أخرى"), self.modify_other, |v, b| v.modify_other = b))
                        .child(Self::perm_switch(cx.entity(), "enc-cleartext", i18n::tr("Leave metadata unencrypted", "ترك البيانات الوصفية غير مشفرة"), self.cleartext_metadata, |v, b| v.cleartext_metadata = b)),
                );
        }

        root.child(file_row(
            i18n::tr("Output file", "ملف الإخراج"),
            self.output.as_ref(),
            i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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
            rtl_row().gap_3().items_center().child(action_button(
                "encrypt-run",
                Icon::new(IconName::Lock),
                if running {
                    i18n::tr("Encrypting…", "جارٍ التشفير…")
                } else {
                    i18n::tr("Encrypt PDF", "تشفير PDF")
                },
                running,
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
                        fail(i18n::tr("Choose a PDF file first.", "اختر ملف PDF أولًا."));
                        return;
                    };
                    let Some(output) = output.clone() else {
                        fail(i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا."));
                        return;
                    };
                    let Some(engine) = engine.clone() else {
                        fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                        return;
                    };
                    if !copy_mode && user_pw != confirm {
                        fail(i18n::tr("User passwords do not match. Type the same password twice.", "كلمتا المرور غير متطابقتين. اكتبهما مرة أخرى."));
                        return;
                    }
                    if copy_mode && copy_source.is_none() {
                        fail(i18n::tr("Choose a source PDF to copy encryption from.", "اختر ملف PDF مصدرًا لنسخ التشفير منه."));
                        return;
                    }
                    crate::presentation::components::ui::save_last_options("encrypt", serde_json::json!({"print": match permissions.print { PrintLevel::None => "None", PrintLevel::Low => "Low", PrintLevel::Full => "Full" }, "modify": match permissions.modify { ModifyLevel::None => "None", ModifyLevel::Assembly => "Assembly", ModifyLevel::Form => "Form", ModifyLevel::Annotate => "Annotate", ModifyLevel::All => "All" }, "extract": permissions.extract, "annotate": permissions.annotate, "form": permissions.form, "accessibility": permissions.accessibility, "assemble": permissions.assemble, "modify_other": permissions.modify_other, "cleartext_metadata": permissions.cleartext_metadata}));
                    cancel_token.store(false, Ordering::Relaxed);
                    let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                    let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                    if !copy_mode && all_files.len() > 1 {
                        let permissions = permissions.clone();
                        let work = cx.background_executor().spawn(async move {
                            let permissions = std::sync::Arc::new(permissions);
                            crate::presentation::components::ui::run_batch("Encrypt PDF", &all_files, "encrypted", |input, output| {
                                encrypt_pdf(&scoped, input, output, &user_pw, &confirm, &owner_pw, (*permissions).clone()).map(|_| ())
                            })
                        });
                        let entity2 = entity.clone();
                        entity.update(cx, |v, cx| {
                            v.status = Status::Running;
                            v.show_details = false;
                            v.task = Some(cx.spawn(async move |_, cx| {
                                let outcome = work.await;
                                cx.update(|cx| {
                                    entity2.update(cx, |v, cx| {
                                        let (done, failed) = (outcome.done, outcome.failed);
                                        v.status = Status::BatchDone { done, failed, first_error: outcome.first_error.clone() };
                                        if failed == 0 {
                                            crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true);
                                        } else {
                                            crate::presentation::shell::toast(cx, outcome.first_error.clone().unwrap_or_else(|| i18n::tr("Some files failed", "فشلت بعض الملفات")), false);
                                        }
                                        v.task = None;
                                        cx.notify();
                                    });
                                });
                            }));
                            cx.notify();
                        });
                        return;
                    }
                    let copy_source = copy_source.clone();
                    let permissions = permissions.clone();
                    let work = cx.background_executor().spawn(async move {
                        if copy_mode {
                            copy_encryption(
                                &scoped,
                                &input,
                                copy_source.as_ref().unwrap(),
                                if copy_pw.is_empty() { None } else { Some(copy_pw) },
                                &output,
                            )
                            .map(|r| EncryptReport { output: r.output, warnings: vec![] })
                        } else {
                            encrypt_pdf(&scoped, &input, &output, &user_pw, &confirm, &owner_pw, permissions)
                        }
                    });
                    let entity2 = entity.clone();
                    entity.update(cx, |v, cx| {
                        v.status = Status::Running;
                        v.show_details = false;
                        v.task = Some(cx.spawn(async move |_, cx| {
                            let result = work.await;
                            cx.update(|cx| {
                                entity2.update(cx, |v, cx| {
                                    v.status = match result {
                                        Ok(report) => Status::Done(report),
                                        Err(e) => Status::Failed {
                                            message: i18n::shape_if_ar(&e.user_message()),
                                            details: e.details().map(str::to_owned),
                                        },
                                    };
                                    match &v.status {
                                        Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Encrypt PDF", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                        Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Encrypt PDF", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
                                        _ => {}
                                    }
                                    v.task = None;
                                    cx.notify();
                                });
                            });
                        }));
                        cx.notify();
                    });
                },
            )),
        )
        .when(!self.extra_files.is_empty(), |c| {
            c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "enc", |v: &mut EncryptView, i| {
                v.extra_files.remove(i);
            }))
        })
        .child(self.status_panel(cx))
    }
}
