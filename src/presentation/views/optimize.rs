use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{optimize_pdf, EngineHandle, OptimizeReport};
use crate::domain::error::AppError;
use crate::domain::operation::{ObjectStreams, OptimizeSettings};
use crate::presentation::components::button::{
    action_button, segmented_group, segmented_option, toggle_switch,
};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, format_bytes, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

type Status = crate::presentation::components::ui::RunState<OptimizeReport>;

/// Optimize PDF tool: linearize + object streams + stream compression + optional image optimization.
pub struct OptimizeView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    output: Option<PathBuf>,
    linearize: bool,
    object_streams: ObjectStreams,
    recompress: bool,
    level_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    images: bool,
    jpeg_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl OptimizeView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let saved = crate::presentation::components::ui::last_options("optimize");
        let get = |k: &str| saved.as_ref().and_then(|v| v.get(k));
        let object_streams = match get("object_streams").and_then(|v| v.as_str()) {
            Some("Preserve") => ObjectStreams::Preserve,
            Some("Disable") => ObjectStreams::Disable,
            _ => ObjectStreams::Generate,
        };
        let level_init = get("level").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let jpeg_init = get("jpeg").and_then(|v| v.as_str()).unwrap_or("").to_string();
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            output: None,
            linearize: get("linearize").and_then(|v| v.as_bool()).unwrap_or(true),
            object_streams,
            recompress: get("recompress").and_then(|v| v.as_bool()).unwrap_or(false),
            level_input: cx.new(|cx| TextInput::new_localized_with(cx, "1-9, blank = default", "1-9، فارغ = افتراضي", false, &level_init)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)", true)),
            images: get("images").and_then(|v| v.as_bool()).unwrap_or(false),
            jpeg_input: cx.new(|cx| TextInput::new_localized_with(cx, "0-100, blank = default", "0-100، فارغ = افتراضي", false, &jpeg_init)),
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
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "optimized");
                self.picked = Some(path);
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
    }

    fn mode_button(entity: Entity<Self>, mode: ObjectStreams, label: String, selected: bool) -> impl IntoElement {
        let id = match mode {
            ObjectStreams::Preserve => "opt-os-preserve",
            ObjectStreams::Generate => "opt-os-generate",
            ObjectStreams::Disable => "opt-os-disable",
        };
        segmented_option(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.object_streams = mode;
                cx.notify();
            });
        })
    }

    fn apply_settings(&mut self, s: OptimizeSettings) {
        self.linearize = s.linearize;
        self.object_streams = s.object_streams;
        self.recompress = s.recompress_flate;
        self.images = s.optimize_images;
    }

    fn preset_button(
        entity: Entity<Self>,
        id: &str,
        label: String,
        preset: OptimizeSettings,
        selected: bool,
    ) -> impl IntoElement {
        segmented_option(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.apply_settings(preset);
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
            "opt",
            &i18n::tr("Structural optimization: linearization, object streams, flate recompression, and size-guarded JPEG optimization.", "تحسين هيكلي: تهيئة للويب، تدفقات الكائنات، إعادة ضغط التدفقات، وتحسين صور JPEG بأمان الحجم."),
            &i18n::tr("Optimizing PDF…", "جارٍ تحسين PDF…"),
            Some(("optimize-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let size_summary = match (report.input_size, report.output_size) {
                    (Some(i), Some(o)) => {
                        let pct = if i > 0 { (o as f64 - i as f64) / i as f64 * 100.0 } else { 0.0 };
                        format!("{}  •  {} → {} ({:+.1}%)", report.output.display(), format_bytes(i), format_bytes(o), pct)
                    }
                    _ => report.output.display().to_string(),
                };
                (i18n::tr("Optimization complete", "اكتمل التحسين"), size_summary, Some(report.output.clone()), Vec::new())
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

impl Render for OptimizeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let lin_entity = cx.entity();
        let rec_entity = cx.entity();
        let img_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let picked = self.picked.clone();
        let extra_files = self.extra_files.clone();
        let output = self.output.clone();
        let linearize = self.linearize;
        let recompress = self.recompress;
        let level_input = self.level_input.clone();
        let password_input = self.password_input.clone();
        let images = self.images;
        let jpeg_input = self.jpeg_input.clone();
        let object_streams = self.object_streams;
        let running = self.status.is_running();
        let is_ar = i18n::is_ar();

        let current_settings = OptimizeSettings {
            linearize,
            object_streams,
            recompress_flate: recompress,
            optimize_images: images,
        };
        let options_card = section_card(i18n::tr("Optimization Settings", "إعدادات التحسين"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Preset", "إعداد مسبق")))
                    .child(
                        segmented_group()
                            .child(Self::preset_button(cx.entity(), "opt-preset-balanced", i18n::tr("Balanced", "متوازن"), OptimizeSettings::balanced(), current_settings == OptimizeSettings::balanced()))
                            .child(Self::preset_button(cx.entity(), "opt-preset-smaller", i18n::tr("Smaller file", "حجم أصغر"), OptimizeSettings::smaller(), current_settings == OptimizeSettings::smaller()))
                            .child(Self::preset_button(cx.entity(), "opt-preset-structure", i18n::tr("Structure only", "بنية فقط"), OptimizeSettings::structure_only(), current_settings == OptimizeSettings::structure_only())),
                    ),
            )
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
            .child(toggle_switch(
                "opt-linearize",
                i18n::tr("Linearize (fast web view)", "تهيئة للويب (Linearize)"),
                linearize,
                move |_, _, cx| {
                    lin_entity.update(cx, |v, cx| {
                        v.linearize = !v.linearize;
                        cx.notify();
                    });
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Object streams", "تدفقات الكائنات")))
                    .child(
                        segmented_group()
                            .child(Self::mode_button(cx.entity(), ObjectStreams::Generate, i18n::tr("Generate (smaller)", "إنشاء (أصغر)"), object_streams == ObjectStreams::Generate))
                            .child(Self::mode_button(cx.entity(), ObjectStreams::Preserve, i18n::tr("Preserve", "احتفاظ"), object_streams == ObjectStreams::Preserve))
                            .child(Self::mode_button(cx.entity(), ObjectStreams::Disable, i18n::tr("Disable (older readers)", "تعطيل (للقارئات الأقدم)"), object_streams == ObjectStreams::Disable)),
                    ),
            )
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
            .child(toggle_switch(
                "opt-recompress",
                i18n::tr("Recompress flate streams", "إعادة ضغط التدفقات (Flate)"),
                recompress,
                move |_, _, cx| {
                    rec_entity.update(cx, |v, cx| {
                        v.recompress = !v.recompress;
                        cx.notify();
                    });
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(is_ar, |d| d.items_end())
                    .child(field_label(i18n::tr("Compression level", "مستوى الضغط")))
                    .child(crate::presentation::components::ui::text_field(level_input.clone(), Theme::FIELD_SHORT)),
            )
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
            .child(toggle_switch(
                "opt-images",
                i18n::tr("Optimize images (JPEG, size-guarded)", "تحسين الصور (JPEG بأمان الحجم)"),
                images,
                move |_, _, cx| {
                    img_entity.update(cx, |v, cx| {
                        v.images = !v.images;
                        cx.notify();
                    });
                },
            ))
            .when(images, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .when(is_ar, |d| d.items_end())
                        .child(field_label(i18n::tr("JPEG quality (0-100)", "جودة JPEG (0-100)")))
                        .child(crate::presentation::components::ui::text_field(jpeg_input.clone(), Theme::FIELD_SHORT)),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-optimize",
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
                    "opt-in",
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
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(i18n::tr("Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)")))
                    .child(crate::presentation::components::ui::text_field(password_input.clone(), Theme::FIELD_STD)),
            )
            .child(options_card)
            .child(file_row(
                i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("optimized.pdf")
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
                    "optimize-run",
                    Icon::new(IconName::Gauge),
                    if running {
                        i18n::tr("Optimizing…", "جارٍ التحسين…")
                    } else {
                        i18n::tr("Optimize PDF", "تحسين PDF")
                    },
                    running,
                    move |_, _, cx| {
                        let level_text = level_input.read(cx).content().trim().to_string();
                        let jpeg_text = jpeg_input.read(cx).content().trim().to_string();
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
                        let Some(output) = output.clone() else {
                            fail(i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا."));
                            return;
                        };
                        let Some(engine) = engine.clone() else {
                            fail(i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()));
                            return;
                        };
                        let level: Option<u8> = match crate::application::parse_compression_level(&level_text) {
                            Ok(v) => v,
                            Err(_) => {
                                fail(i18n::tr("Compression level must be 1-9 or blank.", "مستوى الضغط يجب أن يكون 1-9 أو فارغًا."));
                                return;
                            }
                        };
                        let jpeg: Option<u8> = match crate::application::parse_jpeg_quality(&jpeg_text) {
                            Ok(v) => v,
                            Err(_) => {
                                fail(i18n::tr("JPEG quality must be 0-100 or blank.", "جودة JPEG يجب أن تكون 0-100 أو فارغة."));
                                return;
                            }
                        };
                        crate::presentation::components::ui::save_last_options("optimize", serde_json::json!({"linearize": linearize, "object_streams": match object_streams { ObjectStreams::Generate => "Generate", ObjectStreams::Preserve => "Preserve", ObjectStreams::Disable => "Disable" }, "recompress": recompress, "images": images, "level": level_text, "jpeg": jpeg_text}));
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                        if all_files.len() > 1 {
                            let work = cx.background_executor().spawn(async move {
                                crate::presentation::components::ui::run_batch("Optimize PDF", &all_files, "optimized", |input, output| {
                                    optimize_pdf(&scoped, input, output, linearize, object_streams, recompress, level, images, jpeg, pw.as_deref()).map(|_| ())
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
                            optimize_pdf(&scoped, &input, &output, linearize, object_streams, recompress, level, images, jpeg, pw.as_deref())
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Optimize PDF", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Optimize PDF", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "opt", |v: &mut OptimizeView, i| {
                v.extra_files.remove(i);
            }))
        })
        .child(self.status_panel(cx))
    }
}
