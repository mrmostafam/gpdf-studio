use std::path::PathBuf;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, Context, Entity, MouseButton, Point, Render, ScrollHandle, Task, Window};

use crate::application::{organize_pdf, EngineHandle, OrganizeReport};
use crate::domain::error::AppError;
use crate::domain::page_range::PageRange;
use crate::presentation::components::button::{action_button, toggle_switch};
use crate::presentation::components::drop_zone::drop_zone;
use crate::presentation::components::file_row::{file_row, picked_file_card};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    field_label, rtl_row, section_card,
};
use crate::presentation::i18n;

type Status = crate::presentation::components::ui::RunState<OrganizeReport>;

/// Organize Pages tool: pick pages (typed order) from one PDF into a new file.
pub struct OrganizeView {
    engine: EngineHandle,
    picked: Option<PathBuf>,
    extra_files: Vec<PathBuf>,
    output: Option<PathBuf>,
    range_input: Entity<TextInput>,
    password_input: Entity<TextInput>,
    page_count: Option<u32>,
    thumbs: Vec<PathBuf>,
    thumbs_scroll: ScrollHandle,
    /// While dragging the preview pane thumb: (start mouse y, start scroll offset).
    thumbs_drag: Option<(f32, f32)>,
    show_thumbs: bool,
    cancel: Arc<AtomicBool>,
    status: Status,
    show_details: bool,
    task: Option<Task<()>>,
}

impl OrganizeView {
    pub fn new(cx: &mut Context<Self>, engine: EngineHandle) -> Self {
        let range_init = String::new();
        Self {
            engine,
            picked: None,
            extra_files: Vec::new(),
            output: None,
            range_input: cx.new(|cx| TextInput::new_localized_with(cx, "e.g. 3,1-2,1 (order matters)", "مثال: 3,1-2,1 (الترتيب مهم)", false, &range_init)),
            password_input: cx.new(|cx| TextInput::new_localized(cx, "Password (only if the PDF is encrypted)", "كلمة المرور (فقط لو الملف مشفر)", true)),
            page_count: None,
            thumbs: Vec::new(),
            thumbs_scroll: ScrollHandle::new(),
            thumbs_drag: None,
            show_thumbs: true,
            cancel: Arc::new(AtomicBool::new(false)),
            status: Status::Idle,
            show_details: false,
            task: None,
        }
    }

    pub fn set_picked(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Change… replaces the primary input (and drops batch extras);
        // `add_files` alone would append it to the old batch instead.
        if self.status.is_running() {
            return;
        }
        crate::presentation::components::ui::clear_primary(&mut self.picked, &mut self.extra_files, &mut self.output);
        self.add_files(vec![path], cx);
    }

    pub fn add_files(&mut self, files: Vec<PathBuf>, cx: &mut Context<Self>) {
        // Mid-run drops/picks must not swap files under the in-flight operation.
        if self.status.is_running() {
            return;
        }
        for path in files {
            if self.picked.is_none() {
                crate::presentation::components::ui::on_picked(&mut self.output, &path, "organized");
                self.picked = Some(path.clone());
                self.page_count = None;
                self.cancel.store(false, Ordering::Relaxed);
                self.thumbs = Vec::new();
                self.range_input.update(cx, |t, cx| t.set_content_no_window("", cx));
                self.thumbs_scroll.set_offset(Point::default());
                self.thumbs_drag = None;
                self.status = Status::Idle;
                if let Some(engine) = self.engine.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                    let entity = cx.entity();
                    let thumbs_path = path.clone();
                    let pw_probe = { let t = self.password_input.read(cx).content().trim().to_string(); if t.is_empty() { None } else { Some(t) } };
                    let scoped = crate::application::ScopedEngine::new(engine.clone(), self.cancel.clone());
                    cx.spawn(async move |_, cx| {
                        let count = cx
                            .background_executor()
                            .spawn(async move { crate::application::get_page_count(&scoped, &path, pw_probe.as_deref()) })
                            .await;
                        let _ = cx.update(|cx| {
                            let entity2 = entity.clone();
                            entity.update(cx, |v, cx| {
                                // Drop stale results: the user may already
                                // have picked a different file.
                                if v.picked.as_deref() != Some(thumbs_path.as_path()) {
                                    cx.notify();
                                    return;
                                }
                                if let Ok(n) = count {
                                    v.page_count = n;
                                    if let Some(n) = n {
                                        if n > 50 {
                                            v.show_thumbs = false;
                                        }
                                        if v.show_thumbs {
                                            crate::presentation::components::ui::spawn_thumbnails(cx, entity2, thumbs_path, n, |view: &mut OrganizeView, for_input, thumbs| {
                                                if view.picked.as_deref() == Some(for_input) {
                                                    view.thumbs = thumbs;
                                                }
                                            });
                                        }
                                    }
                                }
                                cx.notify();
                            });
                        });
                    })
                    .detach();
                }
            } else if self.picked.as_deref() != Some(path.as_path()) && !self.extra_files.contains(&path) {
                crate::presentation::components::ui::record_recent(&path);
                self.extra_files.push(path);
            }
        }
        self.status = Status::Idle;
    }

    fn set_show_thumbs(&mut self, on: bool, cx: &mut Context<Self>) {
        self.show_thumbs = on;
        if on && self.thumbs.is_empty() {
            if let (Some(n), Some(picked)) = (self.page_count, self.picked.clone()) {
                let entity = cx.entity();
                crate::presentation::components::ui::spawn_thumbnails(cx, entity, picked, n, |view: &mut OrganizeView, for_input, thumbs| {
                    if view.picked.as_deref() == Some(for_input) {
                        view.thumbs = thumbs;
                    }
                });
            }
        }
    }

    fn toggle_page(&mut self, page: u32, cx: &mut Context<Self>) {
        let Some(count) = self.page_count else { return };
        let text = self.range_input.read(cx).content().to_string();
        let mut pages = crate::presentation::components::ui::pages_for_ui(&text, Some(count));
        if pages.contains(&page) {
            pages.retain(|p| *p != page);
        } else {
            pages.push(page);
        }
        let rendered = PageRange::render_pages(&pages);
        self.range_input.update(cx, |t, cx| t.set_content_no_window(&rendered, cx));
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
            "org",
            &i18n::tr("List the pages to keep, in order. To remove page 4 of 10, enter 1-3,5-10.", "اذكر الصفحات المراد الاحتفاظ بها بالترتيب. لحذف صفحة 4 من 10 اكتب 1-3,5-10."),
            &i18n::tr("Organizing pages…", "جارٍ تنظيم الصفحات…"),
            Some(("organize-cancel".to_string(), Box::new(move |_: &gpui_kit::MouseUpEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                cancel_token.store(true, Ordering::Relaxed);
                cancel_entity.update(cx, |_, cx| cx.notify());
            }) as Box<dyn Fn(&gpui_kit::MouseUpEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static>)),
            |report| {
                let kept = report.pages_kept.map(|n| format!(" • {n} {}", i18n::tr("pages", "صفحات"))).unwrap_or_default();
                (i18n::tr("Organize complete", "اكتمل التنظيم"), format!("{}{}", report.output.display(), kept), Some(report.output.clone()), Vec::new())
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

impl Render for OrganizeView {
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
        let range_input = self.range_input.clone();
        let password_input = self.password_input.clone();
        let running = self.status.is_running();
        let selected_pages: Vec<u32> = crate::presentation::components::ui::pages_for_ui(range_input.read(cx).content(), self.page_count);
        let thumbs_drag_entity = cx.entity();
        let thumbs_drag_end_entity = cx.entity();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .on_mouse_move(move |e, _window, cx| {
                let y = f32::from(e.position.y);
                let dragging = e.dragging();
                thumbs_drag_entity.update(cx, |v, cx| {
                    if !dragging {
                        v.thumbs_drag = None;
                        return;
                    }
                    let Some((start_y, start_cur)) = v.thumbs_drag else { return };
                    let max_off = f32::from(v.thumbs_scroll.max_offset().y);
                    let Some((thumb_h, _)) = crate::presentation::components::ui::thumb_geometry(crate::presentation::components::ui::PREVIEW_TRACK, max_off, start_cur) else { return };
                    let new_cur = crate::presentation::components::ui::thumb_drag_offset(start_cur, start_y, y, max_off, crate::presentation::components::ui::PREVIEW_TRACK - thumb_h);
                    let x = v.thumbs_scroll.offset().x;
                    v.thumbs_scroll.set_offset(Point { x, y: px(-new_cur) });
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                thumbs_drag_end_entity.update(cx, |v, _cx| v.thumbs_drag = None);
            })
            .when(self.picked.is_none(), |col| {
                col.child(drop_zone(
                    "dz-organize",
                    i18n::tr("Drop PDF file here", "أسقط ملف PDF هنا"),
                    i18n::tr("or click here to browse", "أو اضغط هنا لاستعراض الملفات"),
                    {
                        let e = entity.clone();
                        move |_, _, cx| {
                            if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                                e.update(cx, |v, cx| {
                                    v.set_picked(p, cx);
                                    cx.notify();
                                });
                            }
                        }
                    },
                ))
            })
            .when_some(self.picked.as_ref(), |c, path| {
                c.child(picked_file_card(
                    "org-in",
                    i18n::tr("Input PDF", "ملف PDF المدخل"),
                    path,
                    running,
                    move |_, _, cx| {
                        if let Some(p) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                            browse_entity.update(cx, |v, cx| {
                                v.set_picked(p, cx);
                                cx.notify();
                            });
                        }
                    },
                    move |_, _, cx| {
                        clear_entity.update(cx, |v, cx| {
                            crate::presentation::components::ui::clear_primary(&mut v.picked, &mut v.extra_files, &mut v.output);
                            v.page_count = None;
                            v.thumbs.clear();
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
                section_card(i18n::tr("Page Order", "ترتيب الصفحات"))
                    .child(field_label(i18n::tr(
                        "Pages to keep, in order",
                        "الصفحات المحتفظ بها بالترتيب",
                    )))
                    .child(crate::presentation::components::ui::text_field(range_input.clone(), crate::presentation::theme::Theme::FIELD_STD))
                    .child(crate::presentation::components::ui::page_range_chips(range_input.clone(), self.page_count, "org"))
                    .child(crate::presentation::components::ui::page_range_hint(range_input.read(cx).content(), self.page_count, false))
                    .child(toggle_switch("org-show-thumbs", i18n::tr("Show page previews", "إظهار معاينة الصفحات"), self.show_thumbs, {
                        let entity = cx.entity();
                        move |_, _, cx| {
                            entity.update(cx, |v, cx| {
                                let next = !v.show_thumbs;
                                v.set_show_thumbs(next, cx);
                                cx.notify();
                            });
                        }
                    }))
                    .when(self.show_thumbs && self.picked.is_some() && self.thumbs.is_empty(), |c| {
                        c.child(crate::presentation::components::ui::thumbs_empty_hint())
                    })
                    .when(self.show_thumbs && !self.thumbs.is_empty(), |c| {
                        let ent = cx.entity();
                        c.child(crate::presentation::components::ui::preview_pane(
                            ent.clone(),
                            "org",
                            &self.thumbs_scroll,
                            move |e, _, cx| {
                                cx.stop_propagation();
                                let y = f32::from(e.position.y);
                                ent.update(cx, |v, _cx| {
                                    v.thumbs_drag = Some((y, -f32::from(v.thumbs_scroll.offset().y)));
                                });
                            },
                            &self.thumbs,
                            &selected_pages,
                            |v: &mut OrganizeView, cx, p| {
                                v.toggle_page(p, cx);
                            },
                        ))
                    }),
            )
            .child(file_row(
                i18n::tr("Output file", "ملف الإخراج"),
                self.output.as_ref(),
                i18n::tr("No output chosen", "لم يتم اختيار مخرج"),
                move |_, _, cx| {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("organized.pdf")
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
                    "organize-run",
                    Icon::new(IconName::Layers),
                    if running {
                        i18n::tr("Organizing…", "جارٍ التنظيم…")
                    } else {
                        i18n::tr("Organize Pages", "تنظيم الصفحات")
                    },
                    running,
                    move |_, _, cx| {
                        let range_text = range_input.read(cx).content().trim().to_string();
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
                        if range_text.is_empty() {
                            fail(i18n::tr("Enter the pages to keep, e.g. 3,1-2.", "اكتب الصفحات المراد الاحتفاظ بها، مثال 3,1-2."));
                            return;
                        }
                        let pages = match PageRange::parse(&range_text) {
                            Ok(p) => p,
                            Err(e) => {
                                fail(i18n::shape_if_ar(&e.user_message()));
                                return;
                            }
                        };
                        cancel_token.store(false, Ordering::Relaxed);
                        let scoped = crate::application::ScopedEngine::new(engine.clone(), cancel_token.clone());
                        let all_files: Vec<PathBuf> = picked.iter().cloned().chain(extra_files.iter().cloned()).collect();
                        if all_files.len() > 1 {
                            let work = cx.background_executor().spawn(async move {
                                crate::presentation::components::ui::run_batch("Organize Pages", &all_files, "organized", |input, output| {
                                    organize_pdf(&scoped, input, pages.clone(), output, pw.as_deref()).map(|_| ())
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
                            organize_pdf(&scoped, &input, pages, &output, pw.as_deref())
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
                                            Status::Done(_) => { crate::presentation::components::ui::record_history_and_open("Organize Pages", v.picked.as_deref(), v.output.as_deref()); crate::presentation::shell::toast(cx, i18n::tr("Operation completed successfully", "اكتملت العملية بنجاح"), true) }
                                            Status::Failed { message, .. } => { crate::presentation::components::ui::record_history("Organize Pages", v.picked.as_deref(), v.output.as_deref(), false); crate::presentation::shell::toast(cx, message.clone(), false) }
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
                c.child(crate::presentation::components::ui::extra_file_rows(cx.entity(), &self.extra_files, "org", |v: &mut OrganizeView, i| {
                    v.extra_files.remove(i);
                }))
            })
            .child(self.status_panel(cx))
    }
}
