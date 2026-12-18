use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, rgba, Context, Entity, FontWeight, Render, StatefulInteractiveElement,
    Task, Window,
};

use crate::application::{merge_pdfs, EngineHandle, MergeReport};
use crate::domain::error::AppError;
use crate::presentation::components::button::{
    action_button, button_with_icon_state, icon_button_state,
};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, format_bytes};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, text_field,
};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

type Status = crate::presentation::components::ui::RunState<MergeReport>;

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
            .shadow_md()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .text_sm()
            .text_color(rgb(Theme::text()))
            .child(Icon::new(IconName::GripVertical).size(px(14.0)).text_color(rgb(Theme::accent())))
            .child(self.label.clone())
    }
}

/// Merge PDF tool: ordered file list with drag-reorder, output picker, async merge.
pub struct MergeView {
    engine: EngineHandle,
    files: Vec<PathBuf>,
    output: Option<PathBuf>,
    password_input: Entity<TextInput>,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl MergeView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        Self {
            engine,
            files: Vec::new(),
            output: None,
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password if inputs are encrypted (same for all)", "كلمة المرور لو المدخلات مشفرة (نفسها للكل)", true)),
            cancel: Arc::new(AtomicBool::new(false)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>) {
        // A drop/pick landing mid-run must not mutate the list under the
        // in-flight merge or reset Running back to Idle.
        if self.status.is_running() {
            return;
        }
        for f in &files {
            crate::presentation::components::ui::record_recent(f);
        }
        self.files.extend(files);
        if self.output.is_none() {
            if let Some(first) = self.files.first() {
                let first = first.clone();
                crate::presentation::components::ui::on_picked(&mut self.output, &first, "merged");
            }
        }
        self.status = Status::Idle;
    }

    fn file_item_row(
        entity: Entity<Self>,
        index: usize,
        path: PathBuf,
        first: bool,
        last: bool,
        busy: bool,
    ) -> impl IntoElement {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "?".into());
        let name = if i18n::is_ar() {
            crate::presentation::arabic_shape::visual(&name)
        } else {
            name
        };
        let dir = path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let dir = if i18n::is_ar() {
            crate::presentation::arabic_shape::visual(&dir)
        } else {
            dir
        };
        let size_str = std::fs::metadata(&path).ok().map(|m| format_bytes(m.len()));
        let up_entity = entity.clone();
        let down_entity = entity.clone();
        let rm_entity = entity.clone();
        let drop_entity = entity.clone();
        let drag_name = name.clone();
        let is_ar = i18n::is_ar();

        div()
            .id(format!("merge-row-{index}"))
            .flex()
            .when(is_ar, |d| d.flex_row_reverse())
            .when(!is_ar, |d| d.flex_row())
            .items_center()
            .gap_2p5()
            .px_3()
            .py_2p5()
            .rounded_lg()
            .cursor_grab()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .hover(|s| s.border_color(rgb(Theme::border_strong())))
            .on_drag::<usize, RowDragPreview>(index, move |_idx, _offset, _window, cx| {
                let label = drag_name.clone();
                cx.new(|_| RowDragPreview { label })
            })
            .on_drop::<usize>(move |from, _, cx| {
                let from = *from;
                drop_entity.update(cx, |v, cx| {
                    if v.status.is_running() {
                        return;
                    }
                    if from < v.files.len() && from != index {
                        let item = v.files.remove(from);
                        v.files.insert(index.min(v.files.len()), item);
                    }
                    cx.notify();
                });
            })
            .child(Icon::new(IconName::GripVertical).size(px(14.0)).text_color(rgb(Theme::text_dim())))
            .child(
                div()
                    .w(px(24.0))
                    .h(px(24.0))
                    .rounded_md()
                    .bg(rgba(Theme::accent_tint()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(Theme::accent()))
                    .child(format!("{}", index + 1)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(is_ar, |d| d.items_end())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(Theme::text()))
                            .child(name),
                    )
                    .child(
                        rtl_row()
                            .gap_2()
                            .items_center()
                            .when_some(size_str, |r, sz| {
                                r.child(div().text_xs().text_color(rgb(Theme::accent())).child(sz))
                            })
                            .child(div().text_xs().text_color(rgb(Theme::text_dim())).child(dir)),
                    ),
            )
            .when(!first, |r| {
                r.child(icon_button_state(format!("up-{index}"), IconName::ArrowUp, false, busy, &i18n::tr("Move up", "انقل لأعلى"), move |_, _, cx| {
                    up_entity.update(cx, |v, cx| {
                        v.files.swap(index - 1, index);
                        cx.notify();
                    });
                }))
            })
            .when(!last, |r| {
                r.child(icon_button_state(format!("down-{index}"), IconName::ArrowDown, false, busy, &i18n::tr("Move down", "انقل لأسفل"), move |_, _, cx| {
                    down_entity.update(cx, |v, cx| {
                        v.files.swap(index, index + 1);
                        cx.notify();
                    });
                }))
            })
            .child(icon_button_state(format!("rm-{index}"), IconName::Trash, true, busy, &i18n::tr("Remove", "إزالة"), move |_, _, cx| {
                rm_entity.update(cx, |v, cx| {
                    v.files.remove(index);
                    cx.notify();
                });
            }))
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
            "merge",
            &i18n::tr("Drag PDFs here or click Add PDFs, reorder as needed, choose an output file, then click Merge.", "اسحب ملفات PDF هنا أو اضغط إضافة، رتّبها كما تريد، اختر ملف الإخراج، ثم اضغط دمج."),
            &i18n::tr("Merging PDFs…", "جارٍ دمج الملفات…"),
            Some(("merge-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let pages = report.pages.map(|n| format!(" • {n} {}", i18n::tr("pages", "صفحات"))).unwrap_or_default();
                let summary = format!("{} {} → {}{}", report.input_count, i18n::tr("files", "ملفات"), report.output.display(), pages);
                (i18n::tr("Merge complete", "اكتمل الدمج"), summary, Some(report.output.clone()), Vec::new())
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

impl Render for MergeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let add_entity = cx.entity();
        let clear_entity = cx.entity();
        let dz_entity = entity.clone();
        let out_entity = cx.entity();
        let engine = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let cancel_token = self.cancel.clone();
        let files = self.files.clone();
        let output = self.output.clone();
        let password_input = self.password_input.clone();
        let running = self.status.is_running();
        let last = self.files.len().saturating_sub(1);

        let rows: Vec<_> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, p)| Self::file_item_row(entity.clone(), i, p.clone(), i == 0, i == last, running))
            .collect();

        // One file is not yet mergeable: say so here, at the point of use,
        // instead of only as an error after clicking Merge.
        let count_text = if self.files.len() == 1 {
            i18n::shape_if_ar(&i18n::tr(
                "1 file selected — add at least one more to merge",
                "تم اختيار ملف واحد — أضف ملفًا آخر على الأقل للدمج",
            ))
        } else {
            i18n::shape_if_ar(&format!(
                "{} {}",
                self.files.len(),
                if i18n::is_ar() { "ملف محدد" } else { "files selected" }
            ))
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.files.is_empty(), |r| {
                r.child(drop_zone(
                    "dz-merge",
                    i18n::tr("Drop PDF files here", "أسقط ملفات PDF هنا"),
                    i18n::tr("or click here to add PDFs to merge", "أو اضغط هنا لإضافة ملفات PDF للدمج"),
                    move |_, _, cx| {
                        if let Some(picked) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_files() {
                            dz_entity.update(cx, |v, cx| {
                                v.add_files(picked);
                                cx.notify();
                            });
                        }
                    },
                ))
            })
            .child(
                rtl_row()
                    .gap_3()
                    .items_center()
                    .child(button_with_icon_state(
                        "merge-add",
                        Icon::new(IconName::Plus),
                        i18n::tr("Add PDFs…", "إضافة ملفات PDF…"),
                        false,
                        running,
                        move |_, _, cx| {
                            if let Some(picked) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_files() {
                                add_entity.update(cx, |v, cx| {
                                    v.add_files(picked);
                                    cx.notify();
                                });
                            }
                        },
                    ))
                    .when(!self.files.is_empty(), |r| {
                        r.child(button_with_icon_state(
                            "merge-clear",
                            Icon::new(IconName::Trash),
                            i18n::tr("Clear all", "مسح الكل"),
                            false,
                            running,
                            move |_, _, cx| {
                                clear_entity.update(cx, |v, cx| {
                                    v.files.clear();
                                    v.status = Status::Idle;
                                    cx.notify();
                                });
                            },
                        ))
                    })
                    .child(div().flex_1())
                    .child(
                        div()
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .bg(rgb(Theme::control_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border()))
                            .text_xs()
                            .text_color(rgb(Theme::text_muted()))
                            .child(count_text),
                    ),
            )
            .when(!rows.is_empty(), |d| {
                d.child(div().flex().flex_col().gap_2().children(rows))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(field_label(i18n::tr("Password if inputs are encrypted (same for all)", "كلمة المرور لو المدخلات مشفرة (نفسها للكل)")))
                    .child(text_field(password_input.clone(), Theme::FIELD_STD)),
            )
            .child(file_row(
                i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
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
                },
            ))
            .child(
                rtl_row().gap_3().items_center().child(action_button(
                    "merge-run",
                    Icon::new(IconName::Merge),
                    if running {
                        i18n::tr("Merging…", "جارٍ الدمج…")
                    } else {
                        i18n::tr("Merge PDFs", "دمج الملفات")
                    },
                    running,
                    move |_, _, cx| {
                        let fail = |entity: &Entity<Self>, cx: &mut gpui_kit::App, msg: String, details: Option<String>| {
                            entity.update(cx, |v, cx| {
                                v.status = Status::Failed { message: msg, details };
                                cx.notify();
                            });
                        };
                        if files.len() < 2 {
                            fail(&entity, cx, i18n::tr("Choose at least two PDF files to merge.", "اختر ملفين PDF على الأقل للدمج."), None);
                            return;
                        }
                        let Some(output) = output.clone() else {
                            fail(&entity, cx, i18n::tr("Choose an output file first.", "اختر ملف إخراج أولًا."), None);
                            return;
                        };
                        let Some(engine) = engine.clone() else {
                            fail(&entity, cx, i18n::shape_if_ar(&AppError::QpdfNotFound.user_message()), None);
                            return;
                        };
                        let files = files.clone();
                        let output = output.clone();
                        let pw_text = password_input.read(cx).content().to_string();
                        let pw = if pw_text.is_empty() { None } else { Some(pw_text) };
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let work = cx.background_executor().spawn(async move {
                            merge_pdfs(&scoped, files, output, pw.as_deref())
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Merge PDF", v.files.first().map(|p| p.as_path()), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Merge PDF", v.files.first().map(|p| p.as_path()), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
