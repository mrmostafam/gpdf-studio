use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, Render, Task, Window};

use crate::application::{overlay_pdf, OverlayReport, EngineHandle, PdfEngine};
use crate::domain::error::AppError;
use crate::domain::page_range::PageRange;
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
    Done(OverlayReport),
    Failed { message: String, details: Option<String> },
}

/// Overlay/Underlay tool: stamp pages from one PDF onto another.
pub struct OverlayView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    overlay_picked: Option<PathBuf>,
    output: Option<PathBuf>,
    under: bool,
    from_input: Entity<TextInput>,
    to_input: Entity<TextInput>,
    status: Status,
    task: Option<Task<()>>,
}

impl OverlayView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            picked: None,
            overlay_picked: None,
            output: None,
            under: false,
            from_input: cx.new(|cx| TextInput::new_localized(cx, "All pages (e.g. 1-3)", "كل الصفحات (مثال 1-3)", false)),
            to_input: cx.new(|cx| TextInput::new_localized(cx, "Matching pages (e.g. 1-5)", "صفحات مطابقة (مثال 1-5)", false)),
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

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr("Place watermark/stamp pages over (or under) your document pages.", "ضع صفحات العلامة المائية فوق (أو تحت) صفحات مستندك.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Applying…", "جارٍ التطبيق…"))),
            Status::Done(report) => panel
                .child(div().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Overlay complete", "اكتمل الختم")))
                .child(
                    div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                        .child(format!("{} → {}", if report.under { crate::presentation::i18n::tr("Underlaid", "طُبع تحت") } else { crate::presentation::i18n::tr("Overlaid", "طُبع فوق") }, report.output.display())),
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

impl Render for OverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let over_entity = cx.entity();
        let out_entity = cx.entity();
        let mode_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let picked = self.picked.clone();
        let overlay_picked = self.overlay_picked.clone();
        let output = self.output.clone();
        let from_input = self.from_input.clone();
        let to_input = self.to_input.clone();
        let under = self.under;
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            
                        .when(self.picked.is_none(), |col| {
                col.child(drop_zone("dz-overlay", crate::presentation::i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"), crate::presentation::i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"), {
                    let e = entity.clone();
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            e.update(cx, |v, cx| { v.set_picked(p); cx.notify(); });
                        }
                    }
                }))
            })
            .when(self.picked.is_some(), |c| c.child(file_row(
                &crate::presentation::i18n::tr("Base PDF", "PDF الأساسي"),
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
                    .child(button("overlay-mode-over", crate::presentation::i18n::tr("Over (on top)", "فوق (في الأعلى)"), !under, {
                        let e = mode_entity.clone();
                        move |_, _, cx| e.update(cx, |v, cx| { v.under = false; cx.notify(); })
                    }))
                    .child(button("overlay-mode-under", crate::presentation::i18n::tr("Under (behind)", "تحت (في الخلف)"), under, {
                        let e = mode_entity.clone();
                        move |_, _, cx| e.update(cx, |v, cx| { v.under = true; cx.notify(); })
                    })),
            )
            .child(Self::label(&crate::presentation::i18n::tr("Stamp pages (blank = all)", "صفحات الختم (فارغ = الكل)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(from_input.clone()))
            .child(Self::label(&crate::presentation::i18n::tr("Base pages to stamp (blank = matching)", "صفحات الأساس المراد الختم عليها (فارغ = مطابقة)")))
            .child(div().max_w(px(320.0)).when(crate::presentation::i18n::is_ar(), |d| d.ml_auto()).child(to_input.clone()))
            .child(file_row(
                &crate::presentation::i18n::tr("Overlay/underlay PDF (stamp)", "PDF الختم"),
                self.overlay_picked.as_ref(),
                &crate::presentation::i18n::tr("No file selected", "لم يتم اختيار ملف"),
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
            .child(file_row(
                &crate::presentation::i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                &crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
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
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "overlay-run",
                        Icon::new(IconName::Stamp),
                        if running { crate::presentation::i18n::tr("Applying…", "جارٍ التطبيق…") } else { crate::presentation::i18n::tr("Apply Overlay", "تطبيق الختم") },
                        true,
                        move |_, _, cx| {
                            let from_text = from_input.read(cx).content().trim().to_string();
                            let to_text = to_input.read(cx).content().trim().to_string();
                            let mut fail = |msg: String| {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details: None };
                                    cx.notify();
                                });
                            };
                            let Some(input) = picked.clone() else {
                                fail(crate::presentation::i18n::tr("Choose the base PDF first.", "اختر PDF الأساسي أولًا.").into());
                                return;
                            };
                            let Some(overlay) = overlay_picked.clone() else {
                                fail(crate::presentation::i18n::tr("Choose the overlay/underlay PDF first.", "اختر PDF الختم أولًا.").into());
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
                            let parse_opt = |s: &str| -> Result<Option<PageRange>, String> {
                                if s.is_empty() {
                                    Ok(None)
                                } else {
                                    PageRange::parse(s).map(Some).map_err(|e| e.user_message())
                                }
                            };
                            let (from, to) = match (parse_opt(&from_text), parse_opt(&to_text)) {
                                (Ok(f), Ok(t)) => (f, t),
                                (Err(e), _) | (_, Err(e)) => {
                                    fail(e);
                                    return;
                                }
                            };
                            let work = cx.background_executor().spawn(async move {
                                overlay_pdf(engine.as_ref(), &input, &overlay, under, from, to, None, &output)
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
