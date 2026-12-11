use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{optimize_pdf, OptimizeReport, EngineHandle};
use crate::domain::error::AppError;
use crate::domain::operation::ObjectStreams;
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
    Done(OptimizeReport),
    Failed { message: String, details: Option<String> },
}

/// Optimize PDF tool: linearize + object streams + stream compression.
pub struct OptimizeView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    linearize: bool,
    object_streams: ObjectStreams,
    recompress: bool,
    level_input: Entity<TextInput>,
    images: bool,
    jpeg_input: Entity<TextInput>,
    status: Status,
    task: Option<Task<()>>,
}

impl OptimizeView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            output: None,
            linearize: true,
            object_streams: ObjectStreams::Generate,
            recompress: false,
            level_input: cx.new(|cx| TextInput::new_localized(cx, "1-9, blank = default", "1-9، فارغ = افتراضي", false)),
            images: false,
            jpeg_input: cx.new(|cx| TextInput::new_localized(cx, "0-100, blank = default", "0-100، فارغ = افتراضي", false)),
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

    fn mode_button(entity: Entity<Self>, mode: ObjectStreams, label: String, selected: bool) -> impl IntoElement {
        let id = match mode {
            ObjectStreams::Preserve => "opt-os-preserve",
            ObjectStreams::Generate => "opt-os-generate",
            ObjectStreams::Disable => "opt-os-disable",
        };
        button(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.object_streams = mode;
                cx.notify();
            });
        })
    }

    fn size(bytes: u64) -> String {
        if bytes < 1024 {
            format!("{bytes} B")
        } else if bytes < 1024 * 1024 {
            format!("{:.1} KB", bytes as f64 / 1024.0)
        } else {
            format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
        }
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr("Structural optimization: linearization, object streams, stream compression, optional flate recompression and size-guarded JPEG image optimization.", "تحسين هيكلي: تهيئة للويب وتدفقات كائنات وضغط تدفقات وإعادة ضغط وتحسين صور اختياري.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Optimizing…", "جارٍ التحسين…"))),
            Status::Done(report) => {
                panel = panel
                    .child(div().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Optimization complete", "اكتمل التحسين")))
                    .child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("Saved to {}", report.output.display())),
                    );
                if let (Some(i), Some(o)) = (report.input_size, report.output_size) {
                    let pct = if i > 0 { (o as f64 - i as f64) / i as f64 * 100.0 } else { 0.0 };
                    panel = panel.child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("{} → {} ({:+.1}%)", Self::size(i), Self::size(o), pct)),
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

impl Render for OptimizeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let out_entity = cx.entity();
        let lin_entity = cx.entity();
        let rec_entity = cx.entity();
        let img_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let linearize = self.linearize;
        let recompress = self.recompress;
        let level_input = self.level_input.clone();
        let images = self.images;
        let jpeg_input = self.jpeg_input.clone();
        let object_streams = self.object_streams;
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-optimize", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
                    let e = entity.clone();
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            e.update(cx, |v, cx| { v.set_picked(p); cx.notify(); });
                        }
                    }
                }))
            })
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
            .child(
                div().flex().flex_row().gap_3().items_center()
            .child(
                Theme::panel()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_base().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Settings", "الإعدادات")))
                    .child(Self::label(&crate::presentation::i18n::tr("Linearize (web optimization)", "تهيئة للويب (Linearize)")))
                    .child(button(
                        "opt-linearize",
                        if linearize { crate::presentation::i18n::tr("On", "مفعّل") } else { crate::presentation::i18n::tr("Off", "معطّل") },
                        linearize,
                        move |_, _, cx| {
                            lin_entity.update(cx, |v, cx| {
                                v.linearize = !v.linearize;
                                cx.notify();
                            });
                        },
                    )),
            )
            .child(Self::label(&crate::presentation::i18n::tr("Object streams", "تدفقات الكائنات")))
            .child(
                div().flex().flex_row().gap_3()
                    .child(Self::mode_button(cx.entity(), ObjectStreams::Generate, crate::presentation::i18n::tr("Generate (smaller)", "إنشاء (أصغر)"), object_streams == ObjectStreams::Generate))
                    .child(Self::mode_button(cx.entity(), ObjectStreams::Preserve, crate::presentation::i18n::tr("Preserve", "احتفاظ"), object_streams == ObjectStreams::Preserve))
                    .child(Self::mode_button(cx.entity(), ObjectStreams::Disable, crate::presentation::i18n::tr("Disable (older readers)", "تعطيل (لقارئات أقدم)"), object_streams == ObjectStreams::Disable)),
            )
            .child(div().flex().flex_row().gap_3().items_center().child(Self::label(&crate::presentation::i18n::tr("Recompress flate streams", "إعادة ضغط التدفقات"))).child(button("opt-recompress", if recompress { crate::presentation::i18n::tr("On", "مفعّل") } else { crate::presentation::i18n::tr("Off", "معطّل") }, recompress, move |_, _, cx| { rec_entity.update(cx, |v, cx| { v.recompress = !v.recompress; cx.notify(); }); })))
            .child(Self::label(&crate::presentation::i18n::tr("Compression level", "مستوى الضغط")))
            .child(div().max_w(px(200.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(level_input.clone()))
            .child(div().flex().flex_row().gap_3().items_center().child(Self::label(&crate::presentation::i18n::tr("Optimize images (JPEG, size-guarded)", "تحسين الصور (JPEG بأمان الحجم)"))).child(button("opt-images", if images { crate::presentation::i18n::tr("On", "مفعّل") } else { crate::presentation::i18n::tr("Off", "معطّل") }, images, move |_, _, cx| { img_entity.update(cx, |v, cx| { v.images = !v.images; cx.notify(); }); })))
            .when(images, |root| root.child(Self::label(&crate::presentation::i18n::tr("JPEG quality", "جودة JPEG"))).child(div().max_w(px(200.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(jpeg_input.clone())))
            )
            .child(file_row(
                &crate::presentation::i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                &crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "optimize-run",
                        Icon::new(IconName::Gauge),
                        if running { crate::presentation::i18n::tr("Optimizing…", "جارٍ التحسين…") } else { crate::presentation::i18n::tr("Optimize PDF", "تحسين PDF") },
                        true,
                        move |_, _, cx| {
                            let level_text = level_input.read(cx).content().trim().to_string();
                            let jpeg_text = jpeg_input.read(cx).content().trim().to_string();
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
                            let level: Option<u8> = if level_text.is_empty() { None } else { match level_text.parse::<u8>() { Ok(n) if (1..=9).contains(&n) => Some(n), _ => { fail(crate::presentation::i18n::tr("Compression level must be 1-9 or blank.", "مستوى الضغط يجب أن يكون 1-9 أو فارغًا.").into()); return; } } };
                            let jpeg: Option<u8> = if jpeg_text.is_empty() { None } else { match jpeg_text.parse::<u8>() { Ok(n) if n <= 100 => Some(n), _ => { fail(crate::presentation::i18n::tr("JPEG quality must be 0-100 or blank.", "جودة JPEG يجب أن تكون 0-100 أو فارغة.").into()); return; } } };
                            let work = cx.background_executor().spawn(async move {
                                optimize_pdf(engine.as_ref(), &input, &output, linearize, object_streams, recompress, level, images, jpeg)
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
