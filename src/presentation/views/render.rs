use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, Context, Entity, Render, Task, Window};

use crate::application::{export_pages_as_images, extract_images, extract_text, RenderReport};
use crate::application::watermark_pdf;
use crate::presentation::components::button::{
    action_button, segmented_group, segmented_option, toggle_switch,
};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card, status_error, status_idle, status_success,
};
use crate::presentation::i18n;

enum Status {
    Idle,
    Running,
    Done(RenderReport),
    Failed { message: String, details: Option<String> },
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    PageImages,
    Text,
    EmbeddedImages,
    Watermark,
}

/// Render & Extract tool (Pdfium): pages → PNGs, page text → .txt,
/// embedded images → JPEGs. Requires pdfium.dll next to the app (the
/// installer bundles it); without it the run reports a clear error.
pub struct RenderView {
    picked: Option<PathBuf>,
    output: Option<PathBuf>,
    mode: Mode,
    watermark_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    page_numbers: bool,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl RenderView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            picked: None,
            output: None,
            mode: Mode::PageImages,
            watermark_input: cx.new(|cx| TextInput::new_localized(cx, "DRAFT", "DRAFT", false)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)", true)),
            page_numbers: true,
            cancel: Arc::new(AtomicBool::new(false)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    fn suggested_output(&self, input: &Path) -> PathBuf {
        let parent = input.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        match self.mode {
            Mode::Text => {
                let stem = input
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "document".to_string());
                parent.join(format!("{stem}.txt"))
            }
            Mode::Watermark => {
                let stem = input
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "document".to_string());
                parent.join(format!("{stem}-watermarked.pdf"))
            }
            _ => parent,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if matches!(self.status, Status::Running) {
            return;
        }
        crate::presentation::components::ui::record_recent(&path);
        self.output = Some(self.suggested_output(&path));
        self.picked = Some(path);
        self.status = Status::Idle;
    }

    fn mode_button(entity: Entity<Self>, mode: Mode, id: &'static str, label: String, selected: bool) -> impl IntoElement {
        segmented_option(id, label, selected, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                v.mode = mode;
                if let Some(picked) = &v.picked {
                    let picked = picked.clone();
                    v.output = Some(v.suggested_output(&picked));
                }
                cx.notify();
            });
        })
    }

    fn status_panel(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        match &self.status {
            Status::Idle => status_idle(i18n::tr(
                "Render pages to PNG images, extract the text, save the embedded images, or stamp a watermark on every page.",
                "حوّل الصفحات إلى صور PNG، أو استخرج النص أو الصور المدمجة، أو ضع علامة مائية على كل صفحة.",
            )),
            Status::Running => {
                let entity = cx.entity();
                let cancel = self.cancel.clone();
                crate::presentation::components::ui::status_running_cancel(
                    match self.mode {
                        Mode::PageImages => i18n::tr("Rendering pages to images…", "جارٍ تصيير الصفحات إلى صور…"),
                        Mode::Text => i18n::tr("Extracting text…", "جارٍ استخراج النص…"),
                        Mode::EmbeddedImages => i18n::tr("Extracting embedded images…", "جارٍ استخراج الصور المدمجة…"),
                        Mode::Watermark => i18n::tr("Stamping watermark…", "جارٍ وضع العلامة المائية…"),
                    },
                    "render-cancel",
                    move |_, _, cx| {
                        cancel.store(true, Ordering::Relaxed);
                        entity.update(cx, |_v, cx| cx.notify());
                    },
                )
            }
            Status::Done(report) => {
                // `count` means pages (images/text/watermark) or images
                // (embedded); name the actual result, pluralized.
                let n = report.count;
                let one = n == 1;
                let (title, noun) = match self.mode {
                    Mode::PageImages => (
                        i18n::tr("Pages rendered", "تم تصيير الصفحات"),
                        if one { i18n::tr("page image saved to", "صورة صفحة محفوظة في") } else { i18n::tr("page images saved to", "صورة صفحة محفوظة في") },
                    ),
                    Mode::Text => (
                        i18n::tr("Text extracted", "تم استخراج النص"),
                        if one { i18n::tr("page of text saved to", "صفحة نص محفوظة في") } else { i18n::tr("pages of text saved to", "صفحة نص محفوظة في") },
                    ),
                    Mode::EmbeddedImages => (
                        i18n::tr("Images extracted", "تم استخراج الصور"),
                        if one { i18n::tr("embedded image saved to", "صورة مدمجة محفوظة في") } else { i18n::tr("embedded images saved to", "صورة مدمجة محفوظة في") },
                    ),
                    Mode::Watermark => (
                        i18n::tr("Watermark applied", "تم وضع العلامة المائية"),
                        if one { i18n::tr("page watermarked in", "صفحة موسومة في") } else { i18n::tr("pages watermarked in", "صفحة موسومة في") },
                    ),
                };
                status_success(
                    "ren",
                    title,
                    Some(i18n::shape_if_ar(&format!("{n} {noun} → {}", report.output.display()))),
                    Some(report.output.clone()),
                )
            }
            Status::Failed { message, details } => {
                let entity = cx.entity();
                let show = self.show_details;
                status_error(
                    "ren",
                    message.clone(),
                    details.clone(),
                    show,
                    details.as_ref().map(|_| {
                        Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                            entity.update(cx, |v, cx| {
                                v.show_details = !show;
                                cx.notify();
                            });
                        }) as _
                    }),
                )
            }
        }
    }
}

impl Render for RenderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let browse_entity = cx.entity();
        let clear_entity = cx.entity();
        let out_entity = cx.entity();
        let picked = self.picked.clone();
        let output = self.output.clone();
        let watermark_input = self.watermark_input.clone();
        let password_input = self.password_input.clone();
        let page_numbers = self.page_numbers;
        let mode = self.mode;
        let cancel = self.cancel.clone();
        let running = matches!(self.status, Status::Running);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-render",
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
                    "ren-in",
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
                            v.picked = None;
                            v.output = None;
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
                    .child(crate::presentation::components::ui::text_field(password_input.clone(), crate::presentation::theme::Theme::FIELD_STD)),
            )
            .child(
                section_card(i18n::tr("What to extract", "ماذا تستخرج"))
                    .child(
                        segmented_group()
                            .child(Self::mode_button(cx.entity(), Mode::PageImages, "ren-mode-pages", i18n::tr("Pages to PNG", "الصفحات إلى PNG"), mode == Mode::PageImages))
                            .child(Self::mode_button(cx.entity(), Mode::Text, "ren-mode-text", i18n::tr("Text (.txt)", "النص (.txt)"), mode == Mode::Text))
                            .child(Self::mode_button(cx.entity(), Mode::EmbeddedImages, "ren-mode-images", i18n::tr("Embedded images", "الصور المدمجة"), mode == Mode::EmbeddedImages))
                            .child(Self::mode_button(cx.entity(), Mode::Watermark, "ren-mode-watermark", i18n::tr("Watermark", "علامة مائية"), mode == Mode::Watermark)),
                    ),
            )
            .when(mode == Mode::Watermark, |c| {
                let pg_entity = cx.entity();
                c.child(
                    section_card(i18n::tr("Watermark", "علامة مائية"))
                        .child(field_label(i18n::tr("Watermark text", "نص العلامة المائية")))
                        .child(crate::presentation::components::ui::text_field(self.watermark_input.clone(), crate::presentation::theme::Theme::FIELD_STD))
                        .child(toggle_switch("ren-page-numbers", i18n::tr("Add page numbers", "إضافة أرقام الصفحات"), self.page_numbers, move |_, _, cx| {
                            pg_entity.update(cx, |v, cx| {
                                v.page_numbers = !v.page_numbers;
                                cx.notify();
                            });
                        })),
                )
            })
            .child(file_row(
                match mode {
                    Mode::Text => i18n::tr("Output text file", "ملف النص المخرج"),
                    Mode::Watermark => i18n::tr("Output PDF", "ملف PDF المخرج"),
                    _ => i18n::tr("Output folder", "مجلد الإخراج"),
                },
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    let picked_path = match mode {
                        Mode::Text => rfd::FileDialog::new()
                            .add_filter("Text", &["txt"])
                            .set_file_name("document.txt")
                            .save_file(),
                        Mode::Watermark => rfd::FileDialog::new()
                            .add_filter("PDF", &["pdf"])
                            .set_file_name("watermarked.pdf")
                            .save_file(),
                        _ => rfd::FileDialog::new().pick_folder(),
                    };
                    if let Some(p) = picked_path {
                        out_entity.update(cx, |v, cx| {
                            v.output = Some(p);
                            cx.notify();
                        });
                    }
                },
            ))
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "render-run",
                    Icon::new(IconName::Image),
                    if running {
                        match mode {
                            Mode::PageImages => i18n::tr("Rendering…", "جارٍ التصيير…"),
                            Mode::Text => i18n::tr("Extracting…", "جارٍ الاستخراج…"),
                            Mode::EmbeddedImages => i18n::tr("Extracting…", "جارٍ الاستخراج…"),
                            Mode::Watermark => i18n::tr("Stamping…", "جارٍ الوضع…"),
                        }
                    } else {
                        match mode {
                            Mode::PageImages => i18n::tr("Render Pages to PNG", "تصيير الصفحات إلى PNG"),
                            Mode::Text => i18n::tr("Extract Text", "استخراج النص"),
                            Mode::EmbeddedImages => i18n::tr("Extract Embedded Images", "استخراج الصور المدمجة"),
                            Mode::Watermark => i18n::tr("Add Watermark", "إضافة علامة مائية"),
                        }
                    },
                    running,
                    move |_, _, cx| {
                        let watermark_text = watermark_input.read(cx).content().trim().to_string();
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
                            fail(match mode {
                                Mode::Text | Mode::Watermark => i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا."),
                                _ => i18n::tr("Choose an output folder first.", "اختر مجلد إخراج أولًا."),
                            });
                            return;
                        };
                        if mode == Mode::Watermark && watermark_text.is_empty() {
                            fail(i18n::tr("Enter watermark text first.", "اكتب نص العلامة المائية أولًا."));
                            return;
                        }
                        cancel.store(false, Ordering::Relaxed);
                        let cancel = cancel.clone();
                        let work = cx.background_executor().spawn(async move {
                            match mode {
                                Mode::PageImages => export_pages_as_images(&input, &output, &cancel, pw.as_deref()),
                                Mode::Text => extract_text(&input, &output, &cancel, pw.as_deref()),
                                Mode::EmbeddedImages => extract_images(&input, &output, &cancel, pw.as_deref()),
                                Mode::Watermark => watermark_pdf(&input, &output, &watermark_text, page_numbers, &cancel, pw.as_deref()),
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Render & Extract", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Render & Extract", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
            .child(self.status_panel(cx))
    }
}
