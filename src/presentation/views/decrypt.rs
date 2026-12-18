use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{decrypt_pdf, DecryptReport, EngineHandle};
use crate::domain::error::AppError;
use crate::presentation::components::button::{action_button, toggle_switch};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

type Status = crate::presentation::components::ui::RunState<DecryptReport>;

/// Decrypt PDF tool: remove a known password into a separate copy.
pub struct DecryptView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    output: Option<PathBuf>,
    password_input: Entity<TextInput>,
    remove_restrictions: bool,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl DecryptView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            output: None,
            password_input: cx.new(|cx| TextInput::new_localized(cx, "File password", "كلمة مرور الملف", true)),
            remove_restrictions: crate::presentation::components::ui::last_options("decrypt")
                .and_then(|v| v.get("remove_restrictions")?.as_bool())
                .unwrap_or(false),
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
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "decrypted");
                self.picked = Some(path);
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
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

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let entity = cx.entity();
        let cancel_token = self.cancel.clone();
        let cancel_entity = entity.clone();
        let toggle_entity = entity.clone();
        let show = self.show_details;
        let has_details = matches!(self.status, Status::Failed { details: Some(_), .. });
        crate::presentation::components::ui::run_status_panel(
            &self.status,
            "dec",
            &i18n::tr("Creates an unprotected copy. The original file is never changed. Only decrypt files you are authorized to open.", "يُنشئ نسخة غير محمية. الأصل لا يتغير أبدًا. فكّ تشفير الملفات المصرح لك بفتحها فقط."),
            &i18n::tr("Decrypting PDF…", "جارٍ فك التشفير…"),
            Some(("decrypt-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                (i18n::tr("Decryption complete", "اكتمل فك التشفير"), report.output.display().to_string(), Some(report.output.clone()), Vec::new())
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

impl Render for DecryptView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let output = self.output.clone();
        let password_input = self.password_input.clone();
        let remove_restrictions = self.remove_restrictions;
        let rr_entity = cx.entity();
        let running = self.status.is_running();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-decrypt",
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
                    "dec-in",
                    i18n::tr("Encrypted PDF file", "ملف PDF المشفر"),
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
                section_card(i18n::tr("Decryption Options", "خيارات فك التشفير"))
                    .child(field_label(i18n::tr("Password", "كلمة المرور")))
                    .child(crate::presentation::components::ui::text_field(password_input.clone(), Theme::FIELD_STD))
                    .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
                    .child(toggle_switch(
                        "decrypt-rr",
                        i18n::tr(
                            "Also remove restrictions from signed files",
                            "إزالة قيود الملفات الموقعة أيضًا",
                        ),
                        remove_restrictions,
                        move |_, _, cx| {
                            rr_entity.update(cx, |v, cx| {
                                v.remove_restrictions = !v.remove_restrictions;
                                cx.notify();
                            });
                        },
                    )),
            )
            .child(file_row(
                i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                {
                    let picked_for_name = picked.clone();
                    move |_, _, cx| {
                        let name = Self::default_output_name(&picked_for_name);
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
                    }
                },
            ))
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "decrypt-run",
                    Icon::new(IconName::LockOpen),
                    if running {
                        i18n::tr("Decrypting…", "جارٍ فك التشفير…")
                    } else {
                        i18n::tr("Decrypt PDF", "فك تشفير PDF")
                    },
                    running,
                    move |_, _, cx| {
                        let password = password_input.read(cx).content().to_string();
                        let mut fail = |msg: String| {
                            entity.update(cx, |v, cx| {
                                v.status = Status::Failed { message: msg, details: None };
                                cx.notify();
                            });
                        };
                        let Some(input) = picked.clone() else {
                            fail(i18n::tr("Choose an encrypted PDF file first.", "اختر ملف PDF مشفرًا أولًا."));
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
                        if password.is_empty() {
                            fail(i18n::tr("Enter the file's password.", "اكتب كلمة مرور الملف."));
                            return;
                        }
                        crate::presentation::components::ui::save_last_options("decrypt", serde_json::json!({"remove_restrictions": remove_restrictions}));
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                        if all_files.len() > 1 {
                            let work = cx.background_executor().spawn(async move {
                                crate::presentation::components::ui::run_batch("Decrypt PDF", &all_files, "decrypted", |input, output| {
                                    decrypt_pdf(&scoped, input, &password, remove_restrictions, output).map(|_| ())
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
                        let work = cx.background_executor().spawn(async move {
                            decrypt_pdf(&scoped, &input, &password, remove_restrictions, &output)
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Decrypt PDF", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Decrypt PDF", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "dec", |v: &mut DecryptView, i| {
                v.extra_files.remove(i);
            }))
        })
        .child(self.status_panel(cx))
    }
}
