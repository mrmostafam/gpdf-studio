use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::{
    div, prelude::*, px, rgb, AnimationExt, Context, Entity, ExternalPaths, InteractiveElement,
    MouseButton, Point, Render, ScrollHandle, Window, WindowControlArea,
};

use crate::application::{engine_handle, EngineHandle, PdfEngine};
use crate::infrastructure::config;
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::drop::pdf_paths;
use crate::presentation::components::text_input::TextInput;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

/// Lucide icon per tool (gpui-kit-assets catalog).
fn tool_icon(tool: Tool) -> Icon {
    Icon::new(match tool {
        Tool::Home => IconName::House,
        Tool::Merge => IconName::Merge,
        Tool::Split => IconName::Split,
        Tool::Extract => IconName::Scissors,
        Tool::Organize => IconName::Layers,
        Tool::Attachments => IconName::Paperclip,
        Tool::Overlay => IconName::Stamp,
        Tool::Rotate => IconName::RotateCw,
        Tool::Encrypt => IconName::Lock,
        Tool::Decrypt => IconName::LockOpen,
        Tool::Optimize => IconName::Gauge,
        Tool::Info => IconName::Info,
        Tool::Validate => IconName::ShieldCheck,
        Tool::DeepInspect => IconName::FileSearch,
        Tool::Settings => IconName::Settings,
    })
}
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;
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
    q.push_back(Toast { message: message.into(), success, at: Instant::now() });
    while q.len() > 3 {
        q.pop_front();
    }
}

fn drain_toasts() -> Vec<(String, bool)> {
    let mut q = TOASTS.lock().unwrap();
    let now = Instant::now();
    while q.front().is_some_and(|t| now.duration_since(t.at) > Duration::from_secs(5)) {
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
    show_palette: bool,
    palette_input: Entity<TextInput>,
    saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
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
        // Composition root: persisted QPDF path (if any) → shared engine handle.
        let settings = config::load();
        crate::presentation::i18n::set_lang(if settings.lang.as_deref() == Some("ar") {
            crate::presentation::i18n::Lang::Ar
        } else {
            crate::presentation::i18n::Lang::En
        });
        Theme::set_dark(settings.theme.as_deref() != Some("light"));
        #[cfg(windows)]
        if let Some(c) = Theme::detect_system_accent() {
            Theme::set_system_accent(Some(c));
        }
        let engine: Option<Arc<dyn PdfEngine>> = QpdfEngine::new(
            settings.qpdf_path.as_deref(),
            Arc::new(StdRunner),
        )
        .ok()
        .map(|e| Arc::new(e) as _);
        let handle = engine_handle(engine);
        let palette_input = cx.new(|cx| TextInput::new_localized(cx, "Search tools…", "ابحث في الأدوات…", false));
        cx.observe(&palette_input, |_, _, cx| cx.notify()).detach();
        // Watch the toast queue and re-render the shell when it changes.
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

    fn navigate(&mut self, tool: Tool) {
        self.tool = tool;
        self.scroll_handle.set_offset(Point::default());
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
    fn on_tool1(&mut self, _: &Tool1, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(0, cx); }
    fn on_tool2(&mut self, _: &Tool2, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(1, cx); }
    fn on_tool3(&mut self, _: &Tool3, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(2, cx); }
    fn on_tool4(&mut self, _: &Tool4, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(3, cx); }
    fn on_tool5(&mut self, _: &Tool5, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(4, cx); }
    fn on_tool6(&mut self, _: &Tool6, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(5, cx); }
    fn on_tool7(&mut self, _: &Tool7, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(6, cx); }
    fn on_tool8(&mut self, _: &Tool8, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(7, cx); }
    fn on_tool9(&mut self, _: &Tool9, _: &mut Window, cx: &mut Context<Self>) { self.goto_index(8, cx); }

    fn filtered_tools(&self, cx: &gpui_kit::App) -> Vec<Tool> {
        let q = self.palette_input.read(cx).content().trim().to_lowercase();
        Tool::ALL
            .iter()
            .copied()
            .filter(|t| q.is_empty() || t.title().to_lowercase().contains(&q))
            .collect()
    }

    fn on_toggle_palette(&mut self, _: &TogglePalette, window: &mut Window, cx: &mut Context<Self>) {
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
        let tools = self.filtered_tools(cx);
        let rows: Vec<_> = tools
            .iter()
            .map(|t| {
                let e = entity.clone();
                let tool = *t;
                div()
                    .id(format!("palette-{}", t.title()))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        e.update(cx, |v, cx| {
                            v.navigate(tool);
                            v.show_palette = false;
                            cx.notify();
                        });
                    })
                    .child(div().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(tool)))
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(rgb(Theme::text_muted())).child(tool.section()))
            })
            .collect();
        div()
            .absolute()
            .inset_0()
            .bg(gpui_kit::rgba(0x00000059))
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
                    .top(px(72.0))
                    .left(px(0.0))
                    .right(px(0.0))
                    .flex()
                    .flex_row()
                    .justify_center()
                    .child(
                        div()
                            .w(px(520.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_2()
                            .rounded_lg()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border()))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(self.palette_input.clone())
                            .children(rows),
                    ),
            )
    }

    fn tool_card(entity: Entity<Self>, tool: Tool, index: usize) -> impl IntoElement {
        div()
            .id(format!("home-{}", tool.title()))
            .flex_1()
            .h(px(136.0))
            .p_4()
            .rounded_md()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(Theme::accent())).shadow_md())
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |view, cx| {
                    view.navigate(tool);
                    cx.notify();
                });
            })
            .child(
                div().flex().flex_row().items_center()
                    .child(
                        div().w(px(36.0)).h(px(36.0)).rounded_lg()
                            .bg(rgb(Theme::hover_bg()))
                            .flex().items_center().justify_center()
                            .child(tool_icon(tool).size(px(20.0)).text_color(rgb(Theme::accent()))),
                    )
                    .child(div().flex_1())
                    .child(div().text_color(rgb(Theme::text_muted())).child(if crate::presentation::i18n::is_ar() { "←" } else { "→" })),
            )
            .child(div().mt_2().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(tool)))
            .child(div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tool_description(tool)))
    }

    fn home(&self, cx: &mut Context<Self>, cols: usize) -> gpui_kit::Div {
        let entity = cx.entity();
        let qpdf_big = {
            let guard = self.engine.lock().unwrap();
            match guard.as_ref() {
                Some(e) => {
                    let v = e.version();
                    format!("{}.{}.{}", v.0, v.1, v.2)
                }
                None => "—".to_string(),
            }
        };
        let stat = |big: String, label: String, icon: Icon| {
            div()
                .flex_1()
                .px_4()
                .py_4()
                .flex()
                .flex_col()
                .child(
                    div().flex().flex_row().items_center().gap_2()
                        .child(icon.size(px(18.0)).text_color(rgb(Theme::accent())))
                        .child(div().text_xl().text_color(rgb(Theme::text())).child(big)),
                )
                .child(div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(label))
        };
        let divider = || div().w(px(1.0)).my_3().bg(rgb(Theme::border()));
        let mut root = div().flex().flex_col().gap_5().w_full().child(
            div()
                .flex()
                .flex_row()
                .rounded_lg()
                .bg(rgb(Theme::panel_bg()))
                .border_1()
                .border_color(rgb(Theme::border()))
                .shadow_sm()
                .child(stat(qpdf_big, crate::presentation::i18n::tr("QPDF version", "إصدار QPDF"), Icon::new(IconName::FileText)))
                .child(divider())
                .child(stat("13".into(), crate::presentation::i18n::tr("PDF tools", "أداة PDF"), Icon::new(IconName::LayoutGrid)))
                .child(divider())
                .child(stat("AES-256".into(), crate::presentation::i18n::tr("Encryption", "التشفير"), Icon::new(IconName::Lock))),
        );
        let groups: [(&str, &str, &[Tool]); 3] = [
            (
                "CREATE",
                "إنشاء",
                &[Tool::Merge, Tool::Split, Tool::Extract, Tool::Organize, Tool::Attachments, Tool::Overlay],
            ),
            ("PROTECT & OPTIMIZE", "حماية وتحسين", &[Tool::Encrypt, Tool::Decrypt, Tool::Optimize]),
            ("INSPECT", "فحص", &[Tool::Info, Tool::Validate, Tool::DeepInspect]),
        ];
        let mut index = 0usize;
        for (en, ar, group_tools) in groups {
            let mut section = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(Theme::text_muted()))
                        .child(crate::presentation::i18n::tr(en, ar)),
                );
            for row in group_tools.chunks(cols.max(1)) {
                let mut r = div().flex().flex_row().gap_3();
                for t in row {
                    r = r.child(Self::tool_card(entity.clone(), *t, index));
                    index += 1;
                }
                section = section.child(r);
            }
            root = root.child(section);
        }
        root
    }

    fn sidebar_item(entity: Entity<Self>, tool: Tool, selected: bool, compact: bool) -> impl IntoElement {
        let mut item = div()
            .id(tool.title())
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .bg(if selected { rgb(Theme::panel_bg()) } else { rgb(Theme::sidebar_bg()) })
            .text_color(if selected { rgb(Theme::text()) } else { rgb(Theme::text_muted()) })
            .hover(|s| s.bg(rgb(Theme::hover_bg())))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |view, cx| {
                    view.navigate(tool);
                    cx.notify();
                });
            });
        if compact {
            item = item
                .justify_center()
                .px_0()
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if selected { rgb(Theme::accent_tint()) } else { rgb(Theme::sidebar_bg()) })
                        .child(
                            tool_icon(tool)
                                .size(px(18.0))
                                .text_color(rgb(if selected { Theme::accent() } else { Theme::text_muted() })),
                        ),
                );
        } else {
            item = item
                .px_3()
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if selected { rgb(Theme::accent_tint()) } else { rgb(Theme::sidebar_bg()) })
                        .child(
                            tool_icon(tool)
                                .size(px(16.0))
                                .text_color(rgb(if selected { Theme::accent() } else { Theme::text_muted() })),
                        ),
                )
                .child(crate::presentation::i18n::tool_title(tool));
        }
        item
    }

    fn chip(entity: Entity<Self>, tool: Tool, selected: bool) -> impl IntoElement {
        div()
            .id(format!("chip-{}", tool.title()))
            .px_3()
            .py_1()
            .rounded_full()
            .cursor_pointer()
            .flex_none()
            .bg(if selected { rgb(Theme::accent()) } else { rgb(Theme::panel_bg()) })
            .border_1()
            .border_color(if selected { rgb(Theme::accent()) } else { rgb(Theme::border()) })
            .text_color(if selected { rgb(0xffffff) } else { rgb(Theme::text_muted()) })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |view, cx| {
                    view.navigate(tool);
                    cx.notify();
                });
            })
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(tool_icon(tool).size(px(14.0)).text_color(rgb(if selected { 0xffffff } else { Theme::text_muted() })))
            .child(crate::presentation::i18n::tool_title(tool))
    }

    fn workspace(&self, cx: &mut Context<Self>, cols: usize) -> impl IntoElement {
        let mut page = div()
            .relative()
            .flex()
            .flex_col()
            .gap_4()
            .when(crate::presentation::i18n::is_ar(), |d| d.text_right())
            .child(div().text_2xl().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(self.tool)))
            .child(div().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tool_description(self.tool)))
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())));

        page = match self.tool {
            Tool::Home => page.child(self.home(cx, cols)),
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
            gpui_kit::Animation::new(std::time::Duration::from_millis(180))
                .with_easing(gpui_kit::ease_out_quint()),
            |this, delta| this.opacity(delta).top(px((1.0 - delta) * 8.0)),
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
                        view.navigate(Tool::Merge);
                        view.merge_view.update(cx, |v, cx| {
                            v.add_files(pdfs);
                            cx.notify();
                        });
                    }
                    Tool::Merge => {
                        view.merge_view.update(cx, |v, cx| {
                            v.add_files(pdfs);
                            cx.notify();
                        });
                    }
                    Tool::Info => view.info_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Validate => view.validate_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Split => view.split_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Rotate => view.rotate_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Extract => view.extract_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Organize => view.organize_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Attachments => view.attachments_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Overlay => view.overlay_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Encrypt => view.encrypt_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Decrypt => view.decrypt_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Optimize => view.optimize_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::DeepInspect => view.inspect_view.update(cx, |v, cx| { v.set_picked(first); cx.notify(); }),
                    Tool::Settings => {}
                }
                cx.notify();
            });
        }
    }

    fn titlebar(&self, entity: Entity<Self>) -> impl IntoElement {
        let mut bar = div()
            .h(px(40.0))
            .flex()
            .flex_row()
            .items_center()
            .px_3()
            .gap_3()
            .bg(rgb(Theme::sidebar_bg()))
            .border_b_1()
            .border_color(rgb(Theme::border()));
        if crate::presentation::i18n::is_ar() {
            bar = bar.flex_row_reverse();
        }
        bar.child(
                div()
                    .w(px(24.0))
                    .h(px(24.0))
                    .rounded_md()
                    .bg(rgb(Theme::accent()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(0xffffff))
                    .child("G"),
            )
            .child(div().text_sm().text_color(rgb(Theme::text())).child("GPDF Studio"))
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                div().id("win-search").w(px(300.0)).px_3().py_1().rounded_full().cursor_pointer()
                    .flex().flex_row().items_center().gap_1()
                    .border_1().border_color(rgb(Theme::border()))
                    .text_xs().text_color(rgb(Theme::text_muted()))
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
                    .on_mouse_up(MouseButton::Left, {
                        let entity = entity.clone();
                        move |_, window, cx| {
                            entity.update(cx, |v, cx| {
                                v.on_toggle_palette(&TogglePalette, window, cx);
                            });
                        }
                    })
                    .child(Icon::new(IconName::Search).size(px(12.0)).text_color(rgb(Theme::text_muted())))
                    .child("Search tools")
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(rgb(Theme::text_muted())).child("Ctrl+K")),
            )
            .child(
                div().id("win-min").h_full().px_4().cursor_pointer()
                    .flex().flex_row().items_center()
                    .window_control_area(WindowControlArea::Min)
                    .text_color(rgb(Theme::text_muted()))
                    .hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text())))
                    .on_mouse_up(MouseButton::Left, |_, window, _| window.minimize_window())
                    .child(Icon::new(IconName::Minus).size(px(16.0)).text_color(rgb(Theme::text_muted()))),
            )
            .child(
                div().id("win-max").h_full().px_4().cursor_pointer()
                    .flex().flex_row().items_center()
                    .window_control_area(WindowControlArea::Max)
                    .text_color(rgb(Theme::text_muted()))
                    .hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text())))
                    .on_mouse_up(MouseButton::Left, {
                        let entity = entity.clone();
                        move |_, window, cx| {
                            // GPUI's Windows zoom() only ever maximizes; restore
                            // ourselves via resize with the pre-maximize bounds.
                            let was_maximized = window.is_maximized();
                            let saved = if was_maximized {
                                None
                            } else {
                                Some(window.bounds())
                            };
                            entity.update(cx, |view, cx| {
                                if was_maximized {
                                    if let Some(b) = view.saved_bounds {
                                        window.resize(b.size);
                                    }
                                    view.saved_bounds = None;
                                } else {
                                    view.saved_bounds = saved;
                                    window.zoom_window();
                                }
                                cx.notify();
                            });
                        }
                    })
                    .child(Icon::new(IconName::Square).size(px(16.0)).text_color(rgb(Theme::text_muted()))),
            )
            .child(
                div().id("win-close").h_full().px_4().cursor_pointer()
                    .flex().flex_row().items_center()
                    .window_control_area(WindowControlArea::Close)
                    .text_color(rgb(Theme::text_muted()))
                    .hover(|s| s.bg(rgb(Theme::error())).text_color(rgb(0xffffff)))
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.quit())
                    .child(Icon::new(IconName::X).size(px(16.0)).text_color(rgb(Theme::text_muted()))),
            )
    }

    fn toasts_overlay(&self) -> impl IntoElement {
        let mut stack = div()
            .absolute()
            .bottom(px(16.0))
            .flex()
            .flex_col()
            .gap_2()
            .w(px(340.0));
        stack = if crate::presentation::i18n::is_ar() {
            stack.left(px(16.0))
        } else {
            stack.right(px(16.0))
        };
        for (msg, ok) in drain_toasts() {
            stack = stack.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(Theme::panel_bg()))
                    .border_1()
                    .border_color(rgb(if ok { Theme::success() } else { Theme::error() }))
                    .shadow_lg()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(if ok { Theme::success() } else { Theme::error() })))
                    .child(div().text_sm().text_color(rgb(Theme::text())).child(msg)),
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
        let vw = window.viewport_size().width;
        let compact = vw >= px(760.0) && vw < px(1100.0);
        let small = vw < px(760.0);
        let cols = if vw >= px(1000.0) { 3 } else if vw >= px(640.0) { 2 } else { 1 };

        let mut nav_items: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut prev_section = "";
        for t in Tool::ALL {
            let section = t.section();
            if !compact && !section.is_empty() && section != prev_section {
                nav_items.push(
                    div()
                        .mt_4()
                        .mb_1()
                        .px_3()
                        .text_xs()
                        .text_color(rgb(Theme::text_muted()))
                        .child(match section {
                            "TOOLS" => crate::presentation::i18n::tr("TOOLS", "الأدوات"),
                            "INSPECT" => crate::presentation::i18n::tr("INSPECT", "الفحص"),
                            _ => crate::presentation::i18n::tr("SYSTEM", "النظام"),
                        })
                        .into_any_element(),
                );
            }
            prev_section = section;
            nav_items.push(Self::sidebar_item(entity.clone(), t, t == self.tool, compact).into_any_element());
        }

        let qpdf_status = {
            let guard = self.engine.lock().unwrap();
            match guard.as_ref() {
                Some(e) => {
                    let v = e.version();
                    (Theme::success(), format!("QPDF {}.{}.{}", v.0, v.1, v.2))
                }
                None => (Theme::error(), "QPDF not found".to_string()),
            }
        };

        // Custom scrollbar thumb geometry from the scroll handle state.
        let viewport_h = f32::from(window.viewport_size().height);
        let max_off = f32::from(self.scroll_handle.max_offset().y);
        let cur_off = -f32::from(self.scroll_handle.offset().y);
        let scrollbar = if max_off > 0.0 && viewport_h > 0.0 {
            let track = (viewport_h - 16.0).max(40.0);
            let thumb_h = (track * track / (track + max_off)).clamp(24.0, track);
            let thumb_top = if max_off > 0.0 {
                (cur_off / max_off) * (track - thumb_h)
            } else {
                0.0
            };
            Some(
                div()
                    .absolute()
                    .top(px(8.0 + thumb_top))
                    .right(px(4.0))
                    .w(px(6.0))
                    .h(px(thumb_h))
                    .rounded_full()
                    .hover(|s| s.bg(rgb(Theme::accent())))
                    .bg(rgb(Theme::text_muted())),
            )
        } else {
            None
        };

        let drop_entity = entity.clone();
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
        let root = if crate::presentation::i18n::is_ar() {
            root
        } else {
            root
        };
        let mut row = div().flex().flex_1().min_h_0();
        row = if crate::presentation::i18n::is_ar() {
            row.flex_row_reverse()
        } else {
            row.flex_row()
        };
        if !small {
            row = row.child(
                div()
                    .w(px(if compact { 68.0 } else { 230.0 }))
                    .h_full()
                    .bg(rgb(Theme::sidebar_bg()))
                    .when(crate::presentation::i18n::is_ar(), |d| d.border_l_1())
                    .when(!crate::presentation::i18n::is_ar(), |d| d.border_r_1())
                    .border_color(rgb(Theme::border()))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_drop::<ExternalPaths>(Self::drop_handler(entity.clone()))
                    .child(div().h(px(10.0)))
                    .child(
                        div()
                            .id("sidebar-scroll")
                            .flex_1()
                            .min_h_0()
                            .track_scroll(&self.sidebar_scroll)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(nav_items),
                    )
                    .child(
                        div().flex().flex_row().items_center().gap_2()
                            .px_3().py_2().rounded_md()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1().border_color(rgb(Theme::border()))
                            .when(compact, |c| c.justify_center())
                            .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(qpdf_status.0)))
                            .when(!compact, |c| {
                                c.child(div().text_sm().text_color(rgb(Theme::text_muted())).child(qpdf_status.1.clone()))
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
                    .overflow_x_scroll()
                    .children(
                        Tool::ALL
                            .iter()
                            .map(|t| Self::chip(entity.clone(), *t, *t == self.tool).into_any_element())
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
                            div()
                                .p_8()
                                .child(
                                    div()
                                        .w_full()
                                        .max_w(px(860.0))
                                        .when(crate::presentation::i18n::is_ar(), |d| d.ml_auto())
                                        .child(self.workspace(cx, cols)),
                                ),
                        ),
                )
                .when(scrollbar.is_some(), |c| c.child(scrollbar.unwrap())),
        );
        row = row.child(main_col);
        root.child(self.titlebar(entity.clone())).child(row)
            .on_drop::<ExternalPaths>(Self::drop_handler(drop_entity))
            .when(self.show_palette, |r| r.child(self.palette_overlay(cx)))
            .when(!drain_toasts().is_empty(), |r| r.child(self.toasts_overlay()))
    }
}
