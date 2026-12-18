use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, Context, Entity, Render, Task, Window};

use crate::application::{overlay_pdf, EngineHandle, OverlayReport};
use crate::domain::error::AppError;
use crate::domain::page_range::PageRange;
use crate::presentation::components::button::{action_button, segmented_group, segmented_option};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row_id, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;

type Status = crate::presentation::components::ui::RunState<OverlayReport>;

/// Overlay/Underlay tool: stamp pages from one PDF onto another.
pub struct OverlayView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    overlay_picked: Option<PathBuf>,
    output: Option<PathBuf>,
    under: bool,
    from_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    to_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl OverlayView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let saved = crate::presentation::components::ui::last_options("overlay");
        let get = |k: &str| saved.as_ref().and_then(|v| v.get(k));
        let from_init = get("from").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let to_init = get("to").and_then(|v| v.as_str()).unwrap_or("").to_string();
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            overlay_picked: None,
            output: None,
            under: get("under").and_then(|v| v.as_bool()).unwrap_or(false),
            from_input: cx.new(|cx| TextInput::new_localized_with(cx, "All pages (e.g. 1-3)", "كل الصفحات (مثال 1-3)", false, &from_init)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password for the main PDF (only if encrypted)", "كلمة المرور للملف الرئيسي (فقط لو مشفر)", true)),
            to_input: cx.new(|cx| TextInput::new_localized_with(cx, "Matching pages (e.g. 1-5)", "صفحات مطابقة (مثال 1-5)", false, &to_init)),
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
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "stamped");
                self.picked = Some(path);
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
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
            "ovl",
            &i18n::tr("Place watermark/stamp pages over (or under) your document pages.", "ضع صفحات العلامة المائية أو الختم فوق (أو تحت) صفحات مستندك."),
            &i18n::tr("Applying overlay…", "جارٍ تطبيق الختم…"),
            Some(("overlay-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let kind = if report.under { i18n::tr("Underlaid", "طُبع تحت") } else { i18n::tr("Overlaid", "طُبع فوق") };
                (i18n::tr("Overlay complete", "اكتمل الختم"), format!("{kind} → {}", report.output.display()), Some(report.output.clone()), Vec::new())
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

impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let over_entity = cx.entity();
        let out_entity = cx.entity();
        let over_btn_entity = cx.entity();
        let under_btn_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let overlay_picked = self.overlay_picked.clone();
        let output = self.output.clone();
        let from_input = self.from_input.clone();
        let password_input = self.password_input.clone();
        let to_input = self.to_input.clone();
        let under = self.under;
        let running = self.status.is_running();
        let is_ar = i18n::is_ar();

        let stamp_card = section_card(i18n::tr("Stamp & Placement", "الختم والموضع"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Password for the main PDF (only if encrypted)", "كلمة المرور للملف الرئيسي (فقط لو مشفر)")))
                    .child(crate::presentation::components::ui::text_field(password_input.clone(), crate::presentation::theme::Theme::FIELD_STD)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Placement", "الموضع")))
                    .child(
                        segmented_group()
                            .child(segmented_option(
                                "overlay-mode-over",
                                i18n::tr("Over (on top)", "فوق (في الأعلى)"),
                                !under,
                                move |_, _, cx| {
                                    over_btn_entity.update(cx, |v, cx| {
                                        v.under = false;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(segmented_option(
                                "overlay-mode-under",
                                i18n::tr("Under (behind)", "تحت (في الخلف)"),
                                under,
                                move |_, _, cx| {
                                    under_btn_entity.update(cx, |v, cx| {
                                        v.under = true;
                                        cx.notify();
                                    });
                                },
                            )),
                    ),
            )
            .child(file_row_id(
                "ovl-stamp",
                i18n::tr("Overlay / underlay PDF (stamp)", "ملف PDF الختم"),
                self.overlay_picked.as_ref(),
                i18n::tr("No file selected", "لم يتم اختيار ملف"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                        over_entity.update(cx, |v, cx| {
                            v.overlay_picked = Some(p);
                            v.status = Status::Idle;
                            cx.notify();
                        });
                    }
                },
            ))
            .child(field_label(i18n::tr(
                "Stamp pages (blank = all)",
                "صفحات الختم (فارغ = الكل)",
            )))
            .child(crate::presentation::components::ui::text_field(from_input.clone(), crate::presentation::theme::Theme::FIELD_STD))
            .child(field_label(i18n::tr(
                "Base pages to stamp (blank = matching)",
                "صفحات الأساس المراد الختم عليها (فارغ = مطابقة)",
            )))
            .child(crate::presentation::components::ui::text_field(to_input.clone(), crate::presentation::theme::Theme::FIELD_STD));

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-overlay",
                    i18n::tr("Drop base PDF file here", "أسقط ملف PDF الأساسي هنا"),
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
                    "ovl-in",
                    i18n::tr("Base PDF", "ملف PDF الأساسي"),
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
            .child(stamp_card)
            .child(file_row_id(
                "ovl-out",
                i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("stamped.pdf")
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
                    "overlay-run",
                    Icon::new(IconName::Stamp),
                    if running {
                        i18n::tr("Applying…", "جارٍ التطبيق…")
                    } else {
                        i18n::tr("Apply Overlay", "تطبيق الختم")
                    },
                    running,
                    move |_, _, cx| {
                        let from_text = from_input.read(cx).content().trim().to_string();
                        let pw_text = password_input.read(cx).content().to_string();
                        let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                        let to_text = to_input.read(cx).content().trim().to_string();
                        let mut fail = |msg: String| {
                            entity.update(cx, |v, cx| {
                                v.status = Status::Failed { message: msg, details: None };
                                cx.notify();
                            });
                        };
                        let Some(input) = picked.clone() else {
                            fail(i18n::tr("Choose the base PDF first.", "اختر PDF الأساسي أولًا."));
                            return;
                        };
                        let Some(overlay) = overlay_picked.clone() else {
                            fail(i18n::tr("Choose the overlay/underlay PDF first.", "اختر PDF الختم أولًا."));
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
                        let parse_opt = |s: &str| -> Result<Option<PageRange>, String> {
                            if s.is_empty() {
                                Ok(None)
                            } else {
                                PageRange::parse(s).map(Some).map_err(|e| i18n::shape_if_ar(&e.user_message()))
                            }
                        };
                        let (from, to) = match (parse_opt(&from_text), parse_opt(&to_text)) {
                            (Ok(f), Ok(t)) => (f, t),
                            (Err(e), _) | (_, Err(e)) => {
                                fail(e);
                                return;
                            }
                        };
                        crate::presentation::components::ui::save_last_options("overlay", serde_json::json!({"under": under, "from": from_text, "to": to_text}));
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                        if all_files.len() > 1 {
                            let work = cx.background_executor().spawn(async move {
                                crate::presentation::components::ui::run_batch("Overlay / Underlay", &all_files, "stamped", |input, output| {
                                    overlay_pdf(&scoped, input, &overlay, under, from.clone(), to.clone(), None, output, pw.as_deref()).map(|_| ())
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
                            overlay_pdf(&scoped, &input, &overlay, under, from, to, None, &output, pw.as_deref())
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Overlay / Underlay", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Overlay / Underlay", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
                c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "ovl", |v: &mut OverlayView, i| {
                    v.extra_files.remove(i);
                }))
            })
            .child(self.status_panel(cx))
    }
}
