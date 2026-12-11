use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, rgba, AnimationExt, Context, Entity, ExternalPaths, FontWeight,
    InteractiveElement, MouseButton, Point, Render, ScrollHandle, Window,
};

use crate::application::{engine_handle, EngineHandle, PdfEngine};
use crate::infrastructure::config;
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::drop::pdf_paths;
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::rtl_row;
use crate::presentation::i18n;
use crate::presentation::sidebar::tool_icon;
use crate::presentation::state::Tool;
use crate::presentation::theme::{AccentPreset, Theme};
use crate::presentation::views::{
    AttachmentsView, DecryptView, EncryptView, ExtractView, InfoView, InspectView, MergeView,
    OptimizeView, OrganizeView, OverlayView, RotateView, SettingsView, SplitView, ValidateView,
};

gpui_kit::actions!(
    shell_nav,
    [
        NextTool, PrevTool, Tool1, Tool2, Tool3, Tool4, Tool5, Tool6, Tool7, Tool8, Tool9,
        TogglePalette, ClosePalette, PaletteEnter
    ]
);

/// One transient toast notification (bottom corner, auto-dismissed).
#[derive(Clone)]
struct Toast {
    message: String,
    success: bool,
    at: Instant,
}

static TOASTS: Mutex<VecDeque<Toast>> = Mutex::new(VecDeque::new());

/// Queue a toast (called by views on operation completion).
pub fn toast(message: impl Into<String>, success: bool) {
    let mut q = TOASTS.lock().unwrap();
    q.push_back(Toast {
        message: message.into(),
        success,
        at: Instant::now(),
    });
    while q.len() > 3 {
        q.pop_front();
    }
}

fn drain_toasts() -> Vec<(String, bool)> {
    let mut q = TOASTS.lock().unwrap();
    let now = Instant::now();
    while q
        .front()
        .is_some_and(|t| now.duration_since(t.at) > Duration::from_secs(5))
    {
        q.pop_front();
    }
    q.iter().map(|t| (t.message.clone(), t.success)).collect()
}

/// Root view: custom titlebar + sidebar navigation + scrollable workspace.
pub struct ShellView {
    tool: Tool,
    engine: EngineHandle,
    focus_handle: gpui_kit::FocusHandle,
    scroll_handle: ScrollHandle,
    sidebar_scroll: ScrollHandle,
    sidebar_collapsed: bool,
    show_palette: bool,
    palette_input: Entity<TextInput>,
    pub(crate) saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    info_view: Entity<InfoView>,
    validate_view: Entity<ValidateView>,
    merge_view: Entity<MergeView>,
    split_view: Entity<SplitView>,
    rotate_view: Entity<RotateView>,
    organize_view: Entity<OrganizeView>,
    encrypt_view: Entity<EncryptView>,
    decrypt_view: Entity<DecryptView>,
    optimize_view: Entity<OptimizeView>,
    extract_view: Entity<ExtractView>,
    attachments_view: Entity<AttachmentsView>,
    overlay_view: Entity<OverlayView>,
    inspect_view: Entity<InspectView>,
    settings_view: Entity<SettingsView>,
}

impl ShellView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = config::load();
        i18n::set_lang(if settings.lang.as_deref() == Some("ar") {
            i18n::Lang::Ar
        } else {
            i18n::Lang::En
        });
        Theme::set_dark(settings.theme.as_deref() != Some("light"));
        #[cfg(windows)]
        if let Some(c) = Theme::detect_system_accent() {
            Theme::set_system_accent(Some(c));
        }
        if let Some(preset) = settings.accent_preset.as_deref() {
            Theme::set_accent_preset(AccentPreset::from_key(preset));
        } else {
            Theme::set_follow_system_accent(settings.accent_system.unwrap_or(false));
        }

        let engine: Option<Arc<dyn PdfEngine>> =
            QpdfEngine::new(settings.qpdf_path.as_deref(), Arc::new(StdRunner))
                .ok()
                .map(|e| Arc::new(e) as _);
        let handle = engine_handle(engine);
        let palette_input = cx.new(|cx| {
            TextInput::new_localized(cx, "Search tools…", "ابحث في الأدوات…", false)
        });
        cx.observe(&palette_input, |_, _, cx| cx.notify()).detach();

        let weak = cx.weak_entity();
        cx.spawn(async move |_, cx| {
            let mut seen = String::new();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let key = drain_toasts()
                    .iter()
                    .map(|(m, s)| format!("{s}:{m}"))
                    .collect::<Vec<_>>()
                    .join("|");
                if key != seen {
                    seen = key;
                    let _ = cx.update(|cx| {
                        let _ = weak.update(cx, |_, cx| cx.notify());
                    });
                }
            }
        })
        .detach();

        Self {
            tool: Tool::Home,
            focus_handle: cx.focus_handle(),
            engine: handle.clone(),
            scroll_handle: ScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            sidebar_collapsed: false,
            show_palette: false,
            palette_input,
            saved_bounds: None,
            info_view: cx.new(|cx| InfoView::new(cx, handle.clone())),
            validate_view: cx.new(|_| ValidateView::new(handle.clone())),
            merge_view: cx.new(|_| MergeView::new(handle.clone())),
            split_view: cx.new(|cx| SplitView::new(cx, handle.clone())),
            rotate_view: cx.new(|cx| RotateView::new(cx, handle.clone())),
            organize_view: cx.new(|cx| OrganizeView::new(cx, handle.clone())),
            encrypt_view: cx.new(|cx| EncryptView::new(cx, handle.clone())),
            decrypt_view: cx.new(|cx| DecryptView::new(cx, handle.clone())),
            optimize_view: cx.new(|cx| OptimizeView::new(cx, handle.clone())),
            extract_view: cx.new(|cx| ExtractView::new(cx, handle.clone())),
            attachments_view: cx.new(|cx| AttachmentsView::new(cx, handle.clone())),
            overlay_view: cx.new(|cx| OverlayView::new(cx, handle.clone())),
            inspect_view: cx.new(|cx| InspectView::new(cx, handle.clone())),
            settings_view: cx.new(|_| SettingsView::new(handle)),
        }
    }

    pub(crate) fn navigate(&mut self, tool: Tool) {
        self.tool = tool;
        self.scroll_handle.set_offset(Point::default());
    }

    pub(crate) fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    fn cycle(&mut self, dir: i32, cx: &mut Context<Self>) {
        let idx = Tool::ALL.iter().position(|t| *t == self.tool).unwrap_or(0) as i32;
        let next = (idx + dir).rem_euclid(Tool::ALL.len() as i32) as usize;
        self.navigate(Tool::ALL[next]);
        cx.notify();
    }

    fn goto_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(t) = Tool::ALL.get(index) {
            self.navigate(*t);
            cx.notify();
        }
    }

    fn on_next(&mut self, _: &NextTool, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle(1, cx);
    }
    fn on_prev(&mut self, _: &PrevTool, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle(-1, cx);
    }
    fn on_tool1(&mut self, _: &Tool1, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(0, cx);
    }
    fn on_tool2(&mut self, _: &Tool2, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(1, cx);
    }
    fn on_tool3(&mut self, _: &Tool3, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(2, cx);
    }
    fn on_tool4(&mut self, _: &Tool4, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(3, cx);
    }
    fn on_tool5(&mut self, _: &Tool5, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(4, cx);
    }
    fn on_tool6(&mut self, _: &Tool6, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(5, cx);
    }
    fn on_tool7(&mut self, _: &Tool7, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(6, cx);
    }
    fn on_tool8(&mut self, _: &Tool8, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(7, cx);
    }
    fn on_tool9(&mut self, _: &Tool9, _: &mut Window, cx: &mut Context<Self>) {
        self.goto_index(8, cx);
    }

    fn filtered_tools(&self, cx: &gpui_kit::App) -> Vec<Tool> {
        let q = self.palette_input.read(cx).content().trim().to_lowercase();
        if q.is_empty() {
            return Tool::ALL.to_vec();
        }
        Tool::ALL
            .iter()
            .copied()
            .filter(|t| {
                t.title().to_lowercase().contains(&q)
                    || t.description().to_lowercase().contains(&q)
                    || i18n::tool_title(*t).to_lowercase().contains(&q)
                    || i18n::tool_description(*t).to_lowercase().contains(&q)
            })
            .collect()
    }

    pub(crate) fn on_toggle_palette(
        &mut self,
        _: &TogglePalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_palette = !self.show_palette;
        if self.show_palette {
            let handle = self.palette_input.read(cx).handle().clone();
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    fn on_close_palette(&mut self, _: &ClosePalette, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_palette {
            self.show_palette = false;
            cx.notify();
        }
    }

    fn on_palette_enter(&mut self, _: &PaletteEnter, _: &mut Window, cx: &mut Context<Self>) {
        if !self.show_palette {
            return;
        }
        if let Some(first) = self.filtered_tools(cx).first().copied() {
            self.navigate(first);
            self.show_palette = false;
            cx.notify();
        }
    }

    fn palette_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let is_ar = i18n::is_ar();
        let tools = self.filtered_tools(cx);
        let rows: Vec<_> = tools
            .iter()
            .map(|t| {
                let e = entity.clone();
                let tool = *t;
                let accent = tool.category_accent();
                let mut item = div()
                    .id(format!("palette-{}", t.title()))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        e.update(cx, |v, cx| {
                            v.navigate(tool);
                            v.show_palette = false;
                            cx.notify();
                        });
                    });
                item = if is_ar {
                    item.flex_row_reverse()
                } else {
                    item.flex_row()
                };
                item.child(
                    div()
                        .w(px(26.0))
                        .h(px(26.0))
                        .rounded_md()
                        .bg(rgba(Theme::with_alpha(accent, 0x24)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .child(tool_icon(tool).size(px(14.0)).text_color(rgb(accent))),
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
                                .child(i18n::tool_title(tool)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(Theme::text_dim()))
                                .child(i18n::tool_description(tool)),
                        ),
                )
                .when_some(tool.shortcut(), |d, sc| {
                    d.child(
                        div()
                            .px_1p5()
                            .py(px(1.0))
                            .rounded_sm()
                            .bg(rgb(Theme::control_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border()))
                            .text_xs()
                            .text_color(rgb(Theme::text_muted()))
                            .child(sc),
                    )
                })
            })
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(rgba(0x00000073))
            .on_mouse_up(MouseButton::Left, {
                let e = entity.clone();
                move |_, _, cx| {
                    e.update(cx, |v, cx| {
                        v.show_palette = false;
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .absolute()
                    .top(px(64.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .flex_row()
                    .justify_center()
                    .child(
                        div()
                            .w(px(560.0))
                            .max_h(px(460.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2p5()
                            .rounded_xl()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border_strong()))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(self.palette_input.clone())
                            .child(
                                div()
                                    .id("palette-list")
                                    .mt_1()
                                    .max_h(px(360.0))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(rows.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .py_6()
                                                .text_center()
                                                .text_sm()
                                                .text_color(rgb(Theme::text_muted()))
                                                .child(i18n::tr(
                                                    "No matching tools found",
                                                    "لم يتم العثور على أدوات مطابقة",
                                                )),
                                        )
                                    })
                                    .children(rows),
                            ),
                    ),
            )
    }

    fn workspace(&self, cx: &mut Context<Self>, cols: usize) -> impl IntoElement {
        let is_ar = i18n::is_ar();
        let accent = self.tool.category_accent();

        let mut header = rtl_row().items_center().gap_3();
        header = header
            .child(
                div()
                    .w(px(40.0))
                    .h(px(40.0))
                    .rounded_lg()
                    .bg(rgba(Theme::with_alpha(accent, 0x26)))
                    .border_1()
                    .border_color(rgba(Theme::with_alpha(accent, 0x44)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(tool_icon(self.tool).size(px(20.0)).text_color(rgb(accent))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .when(is_ar, |d| d.items_end())
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(Theme::text()))
                            .child(i18n::tool_title(self.tool)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(Theme::text_muted()))
                            .child(i18n::tool_description(self.tool)),
                    ),
            )
            .when_some(self.tool.shortcut(), |d, sc| {
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(Theme::control_bg()))
                        .border_1()
                        .border_color(rgb(Theme::border()))
                        .text_xs()
                        .text_color(rgb(Theme::text_muted()))
                        .child(sc),
                )
            });

        let mut page = div()
            .relative()
            .flex()
            .flex_col()
            .gap_4()
            .when(is_ar, |d| d.text_right())
            .child(header)
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())));

        page = match self.tool {
            Tool::Home => page.child(crate::presentation::home::home(
                cx.entity(),
                &self.engine,
                cols,
            )),
            Tool::Info => page.child(self.info_view.clone()),
            Tool::Validate => page.child(self.validate_view.clone()),
            Tool::Merge => page.child(self.merge_view.clone()),
            Tool::Split => page.child(self.split_view.clone()),
            Tool::Rotate => page.child(self.rotate_view.clone()),
            Tool::Extract => page.child(self.extract_view.clone()),
            Tool::Attachments => page.child(self.attachments_view.clone()),
            Tool::Overlay => page.child(self.overlay_view.clone()),
            Tool::Organize => page.child(self.organize_view.clone()),
            Tool::Encrypt => page.child(self.encrypt_view.clone()),
            Tool::Decrypt => page.child(self.decrypt_view.clone()),
            Tool::Optimize => page.child(self.optimize_view.clone()),
            Tool::DeepInspect => page.child(self.inspect_view.clone()),
            Tool::Settings => page.child(self.settings_view.clone()),
        };

        page.with_animation(
            format!("page-{}", self.tool.title()),
            gpui_kit::Animation::new(Duration::from_millis(160))
                .with_easing(gpui_kit::ease_out_quint()),
            |this, delta| this.opacity(delta).top(px((1.0 - delta) * 6.0)),
        )
    }

    /// Shared OS-file-drop handler: routes dropped PDFs to the active tool.
    fn drop_handler(
        entity: Entity<Self>,
    ) -> impl Fn(&ExternalPaths, &mut Window, &mut gpui_kit::App) + 'static {
        move |paths, _, cx| {
            let pdfs = pdf_paths(paths);
            if pdfs.is_empty() {
                return;
            }
            entity.update(cx, |view, cx| {
                let first = pdfs[0].clone();
                match view.tool {
                    Tool::Home => {
                        // Stay on Home; files are queued in Merge with a toast.
                        let n = pdfs.len();
                        view.merge_view.update(cx, |v, cx| {
                            v.add_files(pdfs);
                            cx.notify();
                        });
                        toast(
                            if crate::presentation::i18n::is_ar() {
                                crate::presentation::arabic_shape::visual(&format!(
                                    "تمت إضافة {n} ملف — افتح دمج للمتابعة"
                                ))
                            } else {
                                format!("{n} file(s) added — open Merge to continue")
                            },
                            true,
                        );
                    }
                    Tool::Merge => {
                        view.merge_view.update(cx, |v, cx| {
                            v.add_files(pdfs);
                            cx.notify();
                        });
                    }
                    Tool::Info => view.info_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Validate => view.validate_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Split => view.split_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Rotate => view.rotate_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Extract => view.extract_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Organize => view.organize_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Attachments => view.attachments_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Overlay => view.overlay_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Encrypt => view.encrypt_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Decrypt => view.decrypt_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Optimize => view.optimize_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::DeepInspect => view.inspect_view.update(cx, |v, cx| {
                        v.set_picked(first);
                        cx.notify();
                    }),
                    Tool::Settings => {}
                }
                cx.notify();
            });
        }
    }

    fn toasts_overlay(&self) -> impl IntoElement {
        let mut stack = div()
            .absolute()
            .bottom(px(16.0))
            .flex()
            .flex_col()
            .gap_2()
            .w(px(350.0));
        stack = if i18n::is_ar() {
            stack.left(px(16.0))
        } else {
            stack.right(px(16.0))
        };
        for (msg, ok) in drain_toasts() {
            let color = if ok { Theme::success() } else { Theme::error() };
            let icon = if ok {
                IconName::CircleCheck
            } else {
                IconName::CircleX
            };
            stack = stack.child(
                rtl_row()
                    .items_center()
                    .gap_2p5()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(Theme::panel_bg()))
                    .border_1()
                    .border_color(rgb(color))
                    .shadow_lg()
                    .child(Icon::new(icon).size(px(16.0)).text_color(rgb(color)))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(Theme::text()))
                            .child(msg),
                    ),
            );
        }
        stack
    }
}

impl gpui_kit::Focusable for ShellView {
    fn focus_handle(&self, _: &gpui_kit::App) -> gpui_kit::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ShellView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let is_ar = i18n::is_ar();
        let vw = window.viewport_size().width;
        let auto_compact = vw >= px(760.0) && vw < px(1060.0);
        let compact = self.sidebar_collapsed || auto_compact;
        let small = vw < px(760.0);
        let cols = if vw >= px(1020.0) {
            3
        } else if vw >= px(640.0) {
            2
        } else {
            1
        };

        // Keep Settings pinned in the sidebar footer so all 14 main items fit cleanly above.
        let mut nav_items: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut prev_section = "";
        for t in Tool::ALL.into_iter().filter(|t| *t != Tool::Settings) {
            let section = t.section();
            if !compact && !section.is_empty() && section != prev_section {
                nav_items.push(
                    div()
                        .mt_2p5()
                        .mb_0p5()
                        .px_2p5()
                        .when(is_ar, |d| d.text_right())
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(Theme::text_dim()))
                        .child(i18n::section_title(section))
                        .into_any_element(),
                );
            }
            prev_section = section;
            nav_items.push(
                crate::presentation::sidebar::sidebar_item(
                    entity.clone(),
                    t,
                    t == self.tool,
                    compact,
                )
                .into_any_element(),
            );
        }

        let (qpdf_color, qpdf_text) = {
            let guard = self.engine.lock().unwrap();
            match guard.as_ref() {
                Some(e) => {
                    let v = e.version();
                    (Theme::success(), format!("QPDF {}.{}.{}", v.0, v.1, v.2))
                }
                None => (
                    Theme::error(),
                    i18n::tr("QPDF not found", "لم يتم العثور على QPDF"),
                ),
            }
        };

        // Custom scrollbar thumb geometry from the scroll handle state.
        let viewport_h = f32::from(window.viewport_size().height);
        let max_off = f32::from(self.scroll_handle.max_offset().y);
        let cur_off = -f32::from(self.scroll_handle.offset().y);
        let scrollbar = if max_off > 0.0 && viewport_h > 0.0 {
            let track = (viewport_h - 64.0).max(40.0);
            let thumb_h = (track * track / (track + max_off)).clamp(28.0, track);
            let thumb_top = (cur_off / max_off) * (track - thumb_h);
            Some(
                div()
                    .absolute()
                    .top(px(8.0 + thumb_top))
                    .when(!is_ar, |d| d.right(px(4.0)))
                    .when(is_ar, |d| d.left(px(4.0)))
                    .w(px(6.0))
                    .h(px(thumb_h))
                    .rounded_full()
                    .hover(|s| s.bg(rgb(Theme::accent())))
                    .bg(rgba(Theme::with_alpha(Theme::text_dim(), 0x88))),
            )
        } else {
            None
        };

        let drop_entity = entity.clone();
        let status_entity = entity.clone();
        let root = Theme::app_bg()
            .relative()
            .flex()
            .flex_col()
            .font_family("Segoe UI Variable Text")
            .key_context("Shell")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_next))
            .on_action(cx.listener(Self::on_prev))
            .on_action(cx.listener(Self::on_tool1))
            .on_action(cx.listener(Self::on_tool2))
            .on_action(cx.listener(Self::on_tool3))
            .on_action(cx.listener(Self::on_tool4))
            .on_action(cx.listener(Self::on_tool5))
            .on_action(cx.listener(Self::on_tool6))
            .on_action(cx.listener(Self::on_tool7))
            .on_action(cx.listener(Self::on_tool8))
            .on_action(cx.listener(Self::on_tool9))
            .on_action(cx.listener(Self::on_toggle_palette))
            .on_action(cx.listener(Self::on_close_palette))
            .on_action(cx.listener(Self::on_palette_enter));

        let mut row = div().flex().flex_1().min_h_0();
        row = if is_ar {
            row.flex_row_reverse()
        } else {
            row.flex_row()
        };

        if !small {
            row = row.child(
                div()
                    .w(px(if compact { 64.0 } else { 236.0 }))
                    .h_full()
                    .bg(rgb(Theme::sidebar_bg()))
                    .when(is_ar, |d| d.border_l_1())
                    .when(!is_ar, |d| d.border_r_1())
                    .border_color(rgb(Theme::border()))
                    .px_3()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .on_drop::<ExternalPaths>(Self::drop_handler(entity.clone()))
                    .child(
                        div()
                            .id("sidebar-scroll")
                            .flex_1()
                            .min_h_0()
                            .track_scroll(&self.sidebar_scroll)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .children(nav_items),
                    )
                    .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())))
                    .child(crate::presentation::sidebar::sidebar_item(
                        entity.clone(),
                        Tool::Settings,
                        self.tool == Tool::Settings,
                        compact,
                    ))
                    .child(
                        div()
                            .id("qpdf-status-pill")
                            .cursor_pointer()
                            .flex()
                            .when(is_ar, |d| d.flex_row_reverse())
                            .when(!is_ar, |d| d.flex_row())
                            .items_center()
                            .gap_2()
                            .px_2p5()
                            .py_1p5()
                            .rounded_md()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border()))
                            .hover(|s| s.border_color(rgb(Theme::accent())))
                            .when(compact, |c| c.justify_center())
                            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                                status_entity.update(cx, |v, cx| {
                                    v.navigate(Tool::Settings);
                                    cx.notify();
                                });
                            })
                            .child(
                                div()
                                    .w(px(8.0))
                                    .h(px(8.0))
                                    .rounded_full()
                                    .bg(rgb(qpdf_color)),
                            )
                            .when(!compact, |c| {
                                c.child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(Theme::text_muted()))
                                        .child(qpdf_text.clone()),
                                )
                            }),
                    ),
            );
        }

        let mut main_col = div().flex_1().min_w_0().flex().flex_col();
        if small {
            main_col = main_col.child(
                div()
                    .id("tools-chips")
                    .flex()
                    .flex_row()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(Theme::border()))
                    .bg(rgb(Theme::sidebar_bg()))
                    .overflow_x_scroll()
                    .children(
                        Tool::ALL
                            .iter()
                            .map(|t| {
                                crate::presentation::sidebar::chip(
                                    entity.clone(),
                                    *t,
                                    *t == self.tool,
                                )
                                .into_any_element()
                            })
                            .collect::<Vec<_>>(),
                    ),
            );
        }
        main_col = main_col.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("workspace-scroll")
                        .h_full()
                        .track_scroll(&self.scroll_handle)
                        .overflow_y_scroll()
                        .on_drop::<ExternalPaths>(Self::drop_handler(entity.clone()))
                        .child(
                            div().px_8().py_6().child(
                                div()
                                    .w_full()
                                    .max_w(px(900.0))
                                    .when(is_ar, |d| d.ml_auto())
                                    .child(self.workspace(cx, cols)),
                            ),
                        ),
                )
                .when_some(scrollbar, |c, sb| c.child(sb)),
        );

        row = row.child(main_col);
        root.child(crate::presentation::titlebar::titlebar(
            entity.clone(),
            self.sidebar_collapsed,
        ))
        .child(row)
        .on_drop::<ExternalPaths>(Self::drop_handler(drop_entity))
        .when(self.show_palette, |r| r.child(self.palette_overlay(cx)))
        .when(!drain_toasts().is_empty(), |r| r.child(self.toasts_overlay()))
    }
}
