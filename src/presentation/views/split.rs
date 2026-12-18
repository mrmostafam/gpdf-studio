use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, Context, Entity, Render, Task, Window};

use crate::application::{split_pdf, EngineHandle, SplitReport};
use crate::domain::error::AppError;
use crate::presentation::components::button::{action_button, segmented_group, segmented_option};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row_id, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    EachPage,
    Grouped,
}

type Status = crate::presentation::components::ui::RunState<SplitReport>;

/// Split PDF tool: input, mode, output folder + naming template, async split.
pub struct SplitView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    output_dir: Option<PathBuf>,
    mode: Mode,
    per_file_input: Entity<TextInput>,
    template_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl SplitView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let saved = crate::presentation::components::ui::last_options("split");
        let get = |k: &str| saved.as_ref().and_then(|v| v.get(k));
        let mode = if get("mode").and_then(|v| v.as_str()) == Some("grouped") {
            Mode::Grouped
        } else {
            Mode::EachPage
        };
        let per_init = get("per_file").and_then(|v| v.as_str()).unwrap_or("1").to_string();
        let tmpl_init = get("template").and_then(|v| v.as_str()).unwrap_or("page-%d.pdf").to_string();
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            output_dir: None,
            mode,
            per_file_input: cx.new(|cx| TextInput::new_with(cx, "1", false, &per_init)),
            template_input: cx.new(|cx| TextInput::new_with(cx, "page-%d.pdf", false, &tmpl_init)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)", true)),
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
        crate::presentation::components::ui::clear_primary(&mut self.picked, &mut self.extra_files, &mut self.output_dir);
        self.add_files(vec![path]);
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if self.status.is_running() {
            return;
        }
        for path in files {
            if self.picked.is_none() {
                crate::presentation::components::ui::record_recent(&path);
                if self.output_dir.is_none() {
                    self.output_dir = path.parent().map(|p| p.to_path_buf());
                }
                self.picked = Some(path);
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let reveal_dir = self.output_dir.clone();
        let entity = cx.entity();
        let cancel_token = self.cancel.clone();
        let cancel_entity = entity.clone();
        let toggle_entity = entity.clone();
        let show = self.show_details;
        let has_details = matches!(self.status, Status::Failed { details: Some(_), .. });
        crate::presentation::components::ui::run_status_panel(
            &self.status,
            "split",
            &i18n::tr("Choose a PDF and an output folder, then click Split.", "اختر ملف PDF ومجلد إخراج ثم اضغط تقسيم."),
            &i18n::tr("Splitting PDF…", "جارٍ تقسيم PDF…"),
            Some(("split-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let pages = report.input_pages.map(|n| format!(" ({n} {})", i18n::tr("pages", "صفحات"))).unwrap_or_default();
                let title = i18n::shape_if_ar(&format!("{}{}", i18n::tr("Split complete", "اكتمل التقسيم"), pages));
                let sub = i18n::shape_if_ar(&format!("{} {}", report.files.len(), if i18n::is_ar() { "ملفات تم إنشاؤها" } else if report.files.len() == 1 { "file created" } else { "files created" }));
                let mut extra: Vec<String> = report.files.iter().take(10).map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
                if report.files.len() > 10 {
                    extra.push(i18n::shape_if_ar(&format!("… {} {}", i18n::tr("and more:", "والمزيد:"), report.files.len() - 10)));
                }
                (title, sub, reveal_dir.clone(), extra)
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

impl Render for SplitView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let dir_entity = cx.entity();
        let mode_each = cx.entity();
        let mode_grouped = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let output_dir = self.output_dir.clone();
        let per_file_input = self.per_file_input.clone();
        let template_input = self.template_input.clone();
        let password_input = self.password_input.clone();
        let cancel_token = self.cancel.clone();
        let mode = self.mode;
        let running = self.status.is_running();
        let is_ar = i18n::is_ar();

        let mut options = section_card(i18n::tr("Split Options", "خيارات التقسيم"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Split mode", "وضع التقسيم")))
                    .child(
                        segmented_group()
                            .child(segmented_option(
                                "split-mode-each",
                                i18n::tr("Every page", "كل صفحة"),
                                mode == Mode::EachPage,
                                move |_, _, cx| {
                                    mode_each.update(cx, |v, cx| {
                                        v.mode = Mode::EachPage;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(segmented_option(
                                "split-mode-grouped",
                                i18n::tr("Grouped pages", "صفحات مجمعة"),
                                mode == Mode::Grouped,
                                move |_, _, cx| {
                                    mode_grouped.update(cx, |v, cx| {
                                        v.mode = Mode::Grouped;
                                        cx.notify();
                                    });
                                },
                            )),
                    ),
            );

        if mode == Mode::Grouped {
            options = options
                .child(field_label(i18n::tr("Pages per file", "صفحات لكل ملف")))
                .child(crate::presentation::components::ui::text_field(per_file_input.clone(), crate::presentation::theme::Theme::FIELD_SHORT));
        }

        options = options
            .child(field_label(i18n::tr(
                "File name pattern (%d = page number)",
                "نمط اسم الملف (%d = رقم الصفحة)",
            )))
            .child(crate::presentation::components::ui::text_field(template_input.clone(), crate::presentation::theme::Theme::FIELD_STD))
            .child(field_label(i18n::tr("Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)")))
            .child(crate::presentation::components::ui::text_field(password_input.clone(), crate::presentation::theme::Theme::FIELD_STD));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-split",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = browse_entity.clone();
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
                    "split-in",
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
                            crate::presentation::components::ui::clear_primary(&mut v.picked, &mut v.extra_files, &mut v.output_dir);
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    },
                ))
            })
            .child(options)
            .child(file_row_id(
                "split-outdir",
                i18n::tr("Output folder", "مجلد الإخراج"),
                self.output_dir.as_ref(),
                i18n::tr("No folder chosen", "لم يتم اختيار مجلد"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        dir_entity.update(cx, |v, cx| {
                            v.output_dir = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "split-run",
                    Icon::new(IconName::Split),
                    if running {
                        i18n::tr("Splitting…", "جارٍ التقسيم…")
                    } else {
                        i18n::tr("Split PDF", "تقسيم PDF")
                    },
                    running,
                    move |_, _, cx| {
                        let per_file_text = per_file_input.read(cx).content().trim().to_string();
                        let template_text = template_input.read(cx).content().trim().to_string();
                        let pw_text = password_input.read(cx).content().to_string();
                        let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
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
                        let Some(dir) = output_dir.clone() else {
                            fail(i18n::tr("Choose an output folder first.", "اختر مجلد إخراج أولًا."));
                            return;
                        };
                        let Some(engine) = engine.clone() else {
                            fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                            return;
                        };
                        let per_file = match mode {
                            Mode::EachPage => 1,
                            Mode::Grouped => match per_file_text.parse::<u32>() {
                                Ok(n) if n >= 1 => n,
                                _ => {
                                    fail(i18n::tr("Pages per file must be a whole number of at least 1.", "عدد الصفحات لكل ملف يجب أن يكون 1 على الأقل."));
                                    return;
                                }
                            },
                        };
                        if template_text.is_empty() {
                            fail(i18n::tr("Enter a file name pattern such as page-%d.pdf.", "اكتب نمط اسم مثل page-%d.pdf."));
                            return;
                        }
                        crate::presentation::components::ui::save_last_options("split", serde_json::json!({"mode": if mode == Mode::Grouped { "grouped" } else { "each" }, "per_file": per_file_text, "template": template_text}));
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                        if all_files.len() > 1 {
                            let work = cx.background_executor().spawn(async move {
                                let mut outcome = crate::presentation::components::ui::BatchOutcome::default();
                                for input in &all_files {
                                    match split_pdf(&scoped, input, &dir, per_file, &template_text, pw.as_deref()) {
                                        Ok(_) => {
                                            outcome.done += 1;
                                            crate::presentation::components::ui::record_history("Split PDF", Some(input), Some(&dir), true);
                                        }
                                        Err(e) => {
                                            outcome.failed += 1;
                                            if outcome.first_error.is_none() {
                                                outcome.first_error = Some(i18n::shape_if_ar(&e.user_message()));
                                            }
                                            crate::presentation::components::ui::record_history("Split PDF", Some(input), Some(&dir), false);
                                            if matches!(e, crate::domain::error::AppError::Cancelled) {
                                                outcome.cancelled = true;
                                                break;
                                            }
                                        }
                                    }
                                }
                                outcome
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
                            split_pdf(&scoped, &input, &dir, per_file, &template_text, pw.as_deref())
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Split PDF", v.picked.as_deref(), v.output_dir.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Split PDF", v.picked.as_deref(), v.output_dir.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
                c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "split", |v: &mut SplitView, i| {
                    v.extra_files.remove(i);
                }))
            })
            .child(self.status_panel(cx))
    }
}
