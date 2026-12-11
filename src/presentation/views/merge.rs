use std::path::PathBuf;

use gpui_kit::{div, prelude::*, px, rgb, Context, Entity, MouseButton, StatefulInteractiveElement, Render, Task, Window};

use crate::application::{merge_pdfs, MergeReport, EngineHandle};
use crate::domain::error::AppError;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::components::button::{button, button_with_icon};
use crate::presentation::theme::Theme;

enum Status {
    Idle,
    Running,
    Done(MergeReport),
    Failed { message: String, details: Option<String> },
}

/// Floating preview shown while dragging a file row.
struct RowDragPreview {
    label: String,
}

impl Render for RowDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::accent()))
            .text_color(rgb(Theme::text()))
            .child(self.label.clone())
    }
}

/// Merge PDF tool: ordered file list, output picker, async merge.
pub struct MergeView {
    engine: EngineHandle,
    files: Vec<PathBuf>,
    output: Option<PathBuf>,
    status: Status,
    task: Option<Task<()>>,
}

impl MergeView {
    pub fn new(engine: EngineHandle) -> Self {
        Self { engine, files: Vec::new(), output: None, status: Status::Idle, task: None }
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        self.files.extend(files);
        self.status = Status::Idle;
    }

    fn file_row(entity: Entity<Self>, index: usize, path: PathBuf, first: bool, last: bool) -> impl IntoElement {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "?".into());
        let dir = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
        let up_entity = entity.clone();
        let down_entity = entity.clone();
        let rm_entity = entity.clone();
        let drop_entity = entity.clone();
        let drag_name = name.clone();
        div()
            .id(format!("merge-row-{index}"))
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_grab()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .on_drag::<usize, RowDragPreview>(index, move |_idx, _offset, _window, cx| {
                let label = drag_name.clone();
                cx.new(|_| RowDragPreview { label })
            })
            .on_drop::<usize>(move |from, _, cx| {
                let from = *from;
                drop_entity.update(cx, |v, cx| {
                    if from < v.files.len() && from != index {
                        let item = v.files.remove(from);
                        v.files.insert(index.min(v.files.len()), item);
                    }
                    cx.notify();
                });
            })
            .child(div().w(px(28.0)).text_color(rgb(Theme::text_muted())).child(format!("{}", index + 1)))
            .child(
                div().flex_1().flex().flex_col()
                    .child(div().text_color(rgb(Theme::text())).child(name))
                    .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(dir)),
            )
            .when(!first, |r| {
                r.child(button(format!("up-{index}"), crate::presentation::i18n::tr("Up", "لأعلى"), false, move |_, _, cx| {
                    up_entity.update(cx, |v, cx| {
                        v.files.swap(index - 1, index);
                        cx.notify();
                    });
                }))
            })
            .when(!last, |r| {
                r.child(button(format!("down-{index}"), crate::presentation::i18n::tr("Down", "لأسفل"), false, move |_, _, cx| {
                    down_entity.update(cx, |v, cx| {
                        v.files.swap(index, index + 1);
                        cx.notify();
                    });
                }))
            })
            .child(button(format!("rm-{index}"), crate::presentation::i18n::tr("Remove", "إزالة"), false, move |_, _, cx| {
                rm_entity.update(cx, |v, cx| {
                    v.files.remove(index);
                    cx.notify();
                });
            }))
    }

    fn status_panel(&self) -> gpui_kit::Div {
        let mut panel = Theme::panel();
        panel = match &self.status {
            Status::Idle => panel.child(
                div().text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr("Drag PDFs here or click Add PDFs, choose an output file, then click Merge.", "اسحب PDFs هنا أو اضغط إضافة، اختر ملف إخراج، ثم اضغط دمج.")),
            ),
            Status::Running => panel.child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Merging…", "جارٍ الدمج…"))),
            Status::Done(report) => {
                let pages = report.pages.map(|n| format!(" — {n} pages")).unwrap_or_default();
                panel
                    .child(div().text_color(rgb(0x46a758)).child(crate::presentation::i18n::tr("Merge complete", "اكتمل الدمج")))
                    .child(
                        div().mt_1().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!(
                                "{} files → {}{}",
                                report.input_count,
                                report.output.display(),
                                pages
                            )),
                    )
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

impl Render for MergeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let add_entity = cx.entity();
        let dz_entity = entity.clone();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap().clone();
        let files = self.files.clone();
        let output = self.output.clone();
        let running = matches!(self.status, Status::Running);
        let last = self.files.len().saturating_sub(1);

        let rows: Vec<_> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, p)| Self::file_row(entity.clone(), i, p.clone(), i == 0, i == last))
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_4()
            
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(button("merge-add", crate::presentation::i18n::tr("Add PDFs…", "إضافة PDFs…"), false, move |_, _, cx| {
                        if let Some(picked) = rfd::FileDialog::new()
                            .add_filter("PDF", &["pdf"])
                            .pick_files()
                        {
                            add_entity.update(cx, |v, cx| {
                                v.files.extend(picked);
                                v.status = Status::Idle;
                                cx.notify();
                            });
                        }
                    }))
                    .child(
                        div().text_sm().text_color(rgb(Theme::text_muted()))
                            .child(format!("{} file(s) selected", self.files.len())),
                    ),
            )
            .when(self.files.is_empty(), |r| {
                r.child(
                    div()
                        .w_full()
                        .p_6()
                        .rounded_lg()
                        .border_1()
                        .border_dashed()
                        .border_color(rgb(Theme::accent()))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(Theme::hover_bg())))
                        .on_mouse_up(MouseButton::Left, {
                            let dz_entity = dz_entity.clone();
                            move |_, _, cx| {
                                if let Some(picked) = rfd::FileDialog::new()
                                    .add_filter("PDF", &["pdf"])
                                    .pick_files()
                                {
                                    dz_entity.update(cx, |v, cx| {
                                        v.add_files(picked);
                                        cx.notify();
                                    });
                                }
                            }
                        })
                        .child(
                            gpui_kit::component::Icon::new(gpui_kit::assets::IconName::FileDown)
                                .size(px(28.0))
                                .text_color(rgb(Theme::accent())),
                        )
                        .child(div().mt_1().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tr("Drop PDF files here", "أسقط ملفات PDF هنا")))
                        .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tr("or click here to add PDFs", "أو اضغط هنا لإضافة PDFs"))),
                )
            })
            .children(rows)
            .child(
                div().flex().flex_row().gap_3().items_center()
                    .child(button("merge-output", "Choose Output…", false, move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("PDF", &["pdf"])
                            .set_file_name("merged.pdf")
                            .save_file()
                        {
                            out_entity.update(cx, |v, cx| {
                                v.output = Some(p);
                                cx.notify();
                            });
                        }
                    }))
                    .child(
                        div().text_color(rgb(Theme::text_muted()))
                            .child(output.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| crate::presentation::i18n::tr("No output chosen", "لم يتم اختيار مخرج").into())),
                    ),
            )
            .child(
                div().flex().flex_row().gap_3().items_center().child(
                    button_with_icon(
                        "merge-run",
                        Icon::new(IconName::Merge),
                        if running { crate::presentation::i18n::tr("Merging…", "جارٍ الدمج…") } else { crate::presentation::i18n::tr("Merge PDFs", "دمج PDFs") },
                        true,
                        move |_, _, cx| {
                            let fail = |entity: &Entity<Self>, cx: &mut gpui_kit::App, msg: String, details: Option<String>| {
                                entity.update(cx, |v, cx| {
                                    v.status = Status::Failed { message: msg, details };
                                    cx.notify();
                                });
                            };
                            if files.len() < 2 {
                                fail(&entity, cx, crate::presentation::i18n::tr("Choose at least two PDF files to merge.", "اختر ملفين PDF على الأقل للدمج.").into(), None);
                                return;
                            }
                            let Some(output) = output.clone() else {
                                fail(&entity, cx, crate::presentation::i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا.").into(), None);
                                return;
                            };
                            let Some(engine) = engine.clone() else {
                                fail(&entity, cx, AppError::QpdfNotFound.user_message(), None);
                                return;
                            };
                            let files = files.clone();
                            let output = output.clone();
                            let work = cx.background_executor().spawn(async move {
                                merge_pdfs(engine.as_ref(), files, output)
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
