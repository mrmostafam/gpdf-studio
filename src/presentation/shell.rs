use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, AnimationExt, Context, Entity, ExternalPaths, FontWeight,
    InteractiveElement, MouseButton, Point, Render, ScrollHandle, Window,
};

use crate::application::{engine_handle, EngineHandle, PdfEngine};
use crate::infrastructure::config;
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::components::drop::{files_for_tool, is_batch_tool, pdf_paths};
use crate::presentation::components::text_input::TextInput;
use crate::presentation::components::ui::{
    icon_tile, rtl_row, scroll_thumb, thumb_drag_offset, thumb_geometry,
};
use crate::presentation::i18n;
use crate::presentation::sidebar::tool_icon;
use crate::presentation::state::Tool;
use crate::presentation::theme::{AccentPreset, Theme};
use crate::presentation::views::{
    AttachmentsView, DecryptView, EncryptView, ExtractView, InfoView, InspectView, MergeView,
    MetadataView, OptimizeView, OrganizeView, OverlayView, RenderView, RotateView, SettingsView,
    SplitView, ValidateView,
};

gpui_kit::actions!(
    shell_nav,
    [
        NextTool, PrevTool, Tool1, Tool2, Tool3, Tool4, Tool5, Tool6, Tool7, Tool8, Tool9,
        TogglePalette, ClosePalette, PaletteEnter, PaletteUp, PaletteDown, FocusNext, FocusPrev
    ]
);

mod overlays;
mod toasts;

pub use toasts::toast;
use toasts::drain_toasts;


/// Whether the effective accent preset is the Windows system accent.
/// Only then is the `reg query` spawn in `Theme::detect_system_accent` worth paying for.
fn wants_system_accent(settings: &config::Settings) -> bool {
    match settings.accent_preset.as_deref() {
        Some(preset) => preset == "system",
        None => settings.accent_system.unwrap_or(false),
    }
}

/// Adopt the background startup probe result without clobbering an engine the
/// user already applied in Settings. Returns true when still missing
/// (caller shows the "QPDF not found" toast).
fn adopt_engine(
    current: &mut Option<Arc<dyn PdfEngine>>,
    found: Option<Arc<dyn PdfEngine>>,
) -> bool {
    if current.is_none() {
        *current = found;
    }
    current.is_none()
}

/// Workspace scrollbar track length (px): the viewport height minus the
/// 64px of window chrome, at least 40px. Thumb geometry/drag math lives in
/// `components::ui` (`thumb_geometry` / `thumb_drag_offset` / `scroll_thumb`),
/// shared with the preview panes.
fn scrollbar_track(viewport_h: f32) -> f32 {
    (viewport_h - 64.0).max(40.0)
}

/// Root view: custom titlebar + sidebar navigation + scrollable workspace.
pub struct ShellView {
    tool: Tool,
    engine: EngineHandle,
    /// False while the background QPDF probe is still running.
    engine_checked: bool,
    focus_handle: gpui_kit::FocusHandle,
    scroll_handle: ScrollHandle,
    /// While dragging the workspace scrollbar thumb: (start mouse y, start scroll offset).
    scrollbar_drag: Option<(f32, f32)>,
    sidebar_scroll: ScrollHandle,
    sidebar_collapsed: bool,
    show_palette: bool,
    palette_selected: usize,
    pending_drop: Option<Vec<PathBuf>>,
    palette_input: Entity<TextInput>,
    pub(crate) saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    last_saved_bounds: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    last_bounds_save: Instant,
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
    metadata_view: Entity<MetadataView>,
    render_view: Entity<RenderView>,
    settings_view: Entity<SettingsView>,
}

impl ShellView {
    pub fn new_with_files(cx: &mut Context<Self>, initial_files: Vec<PathBuf>) -> Self {
        let settings = config::load();
        // Arabic disabled by user request (2026-12-18) until further notice;
        // i18n/RTL infrastructure stays dormant in the tree.
        i18n::set_lang(i18n::Lang::En);
        let dark = match settings.theme.as_deref() {
            Some("light") => false,
            Some("system") => Theme::detect_system_dark().unwrap_or(true),
            _ => true,
        };
        Theme::set_dark(dark);
        Theme::set_reduce_motion(settings.reduce_motion);
        #[cfg(windows)]
        if wants_system_accent(&settings) {
            if let Some(c) = Theme::detect_system_accent() {
                Theme::set_system_accent(Some(c));
            }
        }
        if let Some(preset) = settings.accent_preset.as_deref() {
            Theme::set_accent_preset(AccentPreset::from_key(preset));
        } else {
            Theme::set_follow_system_accent(settings.accent_system.unwrap_or(false));
        }

        // Probe QPDF off the UI thread: the OS window is already shown by the
        // time ShellView::new runs, so a synchronous `qpdf --version` here
        // would leave it black until the probe finishes.
        let handle = engine_handle(None);
        let engine_handle_bg = handle.clone();
        let qpdf_path = settings.qpdf_path.clone();
        let engine_weak = cx.weak_entity();
        cx.spawn(async move |_, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    match QpdfEngine::new(qpdf_path.as_deref(), Arc::new(StdRunner)) {
                        Ok(e) => Some(Arc::new(e) as Arc<dyn PdfEngine>),
                        Err(e) => {
                            tracing::warn!("QPDF engine unavailable: {e}");
                            None
                        }
                    }
                })
                .await;
            let missing = {
                let mut guard = engine_handle_bg.lock().unwrap_or_else(|e| e.into_inner());
                adopt_engine(&mut guard, found)
            };
            let missing_msg = if missing {
                Some(i18n::tr(
                    "QPDF not found. Configure it in Settings.",
                    "QPDF غير موجود. اضبطه من الإعدادات.",
                ))
            } else {
                None
            };
            let _ = cx.update(|cx| {
                if let Some(msg) = missing_msg {
                    toast(cx, msg, false);
                }
                let _ = engine_weak.update(cx, |v, cx| {
                    v.engine_checked = true;
                    cx.notify();
                });
            });
        })
        .detach();
        let palette_input = cx.new(|cx| {
            TextInput::new_localized(cx, "Search tools…", "ابحث في الأدوات…", false)
        });
        cx.observe(&palette_input, |_, _, cx| cx.notify()).detach();

        toasts::set_shell_entity(cx.weak_entity());

        let mut view = Self {
            tool: Tool::Home,
            focus_handle: cx.focus_handle(),
            engine: handle.clone(),
            engine_checked: false,
            scroll_handle: ScrollHandle::new(),
            scrollbar_drag: None,
            sidebar_scroll: ScrollHandle::new(),
            sidebar_collapsed: false,
            show_palette: false,
            palette_selected: 0,
            pending_drop: None,
            palette_input,
            saved_bounds: None,
            last_saved_bounds: None,
            last_bounds_save: Instant::now(),
            info_view: cx.new(|cx| InfoView::new(cx, handle.clone())),
            validate_view: cx.new(|cx| ValidateView::new(cx, handle.clone())),
            merge_view: cx.new(|cx| MergeView::new(cx, handle.clone())),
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
            metadata_view: cx.new(|cx| MetadataView::new(cx, handle.clone())),
            render_view: cx.new(|cx| RenderView::new(cx)),
            settings_view: cx.new(|_| SettingsView::new(handle)),
        };
        if !initial_files.is_empty() {
            view.pending_drop = Some(initial_files);
        }
        view
    }

    pub(crate) fn navigate(&mut self, tool: Tool) {
        self.tool = tool;
        self.scroll_handle.set_offset(Point::default());
    }

    /// Show the Home drop picker for `files` (used by Home recent/history rows).
    pub(crate) fn offer_drop(&mut self, files: Vec<PathBuf>) {
        self.navigate(Tool::Home);
        self.pending_drop = Some(files);
    }

    pub(crate) fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    /// While a modal overlay (palette/drop picker) is open, background
    /// navigation shortcuts must not fire.
    fn modal_open(&self) -> bool {
        self.show_palette || self.pending_drop.is_some()
    }

    fn cycle(&mut self, dir: i32, cx: &mut Context<Self>) {
        if self.modal_open() {
            return;
        }
        let idx = Tool::ALL.iter().position(|t| *t == self.tool).unwrap_or(0) as i32;
        let next = (idx + dir).rem_euclid(Tool::ALL.len() as i32) as usize;
        self.navigate(Tool::ALL[next]);
        cx.notify();
    }

    fn goto_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.modal_open() {
            return;
        }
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


    /// Fixed page header (rendered outside the scroll area so it stays
    /// visible while long tool pages scroll under it). Quieter: the header
    /// carries the panel surface + neutral border as the Home cards do —
    /// category color lives on the tile glyph only, so the pinned band
    /// identifies the page without competing with the work below it.
    fn page_header(&self) -> impl IntoElement {
        let is_ar = i18n::is_ar();
        let accent = self.tool.category_accent();

        let mut header = rtl_row()
            .items_center()
            .gap_3()
            .px_4()
            .py_3()
            .rounded_lg()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()));
        header = header
            .child(if self.tool == Tool::Home {
                gpui_kit::img(Theme::logo_path())
                    .w(px(44.0))
                    .h(px(44.0))
                    .flex_none()
                    .into_any_element()
            } else {
                icon_tile(tool_icon(self.tool), accent, 40.0, 20.0, true)
                    .into_any_element()
            })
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
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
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

        header
    }

    fn workspace(&self, cx: &mut Context<Self>, cols: usize) -> impl IntoElement {
        let is_ar = i18n::is_ar();

        let mut page = div()
            .relative()
            .flex()
            .flex_col()
            .gap_4()
            .when(is_ar, |d| d.text_right());

        page = match self.tool {
            Tool::Home => page.child(crate::presentation::home::home(
                cx.entity(),
                &self.engine,
                self.engine_checked,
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
            Tool::Metadata => page.child(self.metadata_view.clone()),
            Tool::Render => page.child(self.render_view.clone()),
            Tool::Settings => page.child(self.settings_view.clone()),
        };

        if Theme::reduce_motion() {
            page.into_any_element()
        } else {
            page.with_animation(
                format!("page-{}", self.tool.title()),
                gpui_kit::Animation::new(Duration::from_millis(160))
                    .with_easing(gpui_kit::ease_out_quint()),
                |this, delta| this.opacity(delta).top(px((1.0 - delta) * 6.0)),
            )
            .into_any_element()
        }
    }

    /// Navigate to `tool`; deliver a pending Home drop there if one is waiting.
    fn pick_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.navigate(tool);
        self.show_palette = false;
        if !matches!(tool, Tool::Home | Tool::Settings) {
            if let Some(pdfs) = self.pending_drop.take() {
                self.deliver(tool, pdfs, cx);
            }
        }
        cx.notify();
    }

    /// Hand dropped PDFs to `tool`'s view (Merge gets all, others the first).
    fn deliver(&mut self, tool: Tool, pdfs: Vec<PathBuf>, cx: &mut Context<Self>) {
        let dropped = pdfs.len();
        let files = files_for_tool(tool, pdfs);
        let Some(first) = files.first().cloned() else {
            return;
        };
        if dropped > 1 && !is_batch_tool(tool) {
            toast(
                cx,
                i18n::tr(
                    "Only the first file will be used",
                    "سيتم استخدام الملف الأول فقط",
                ),
                false,
            );
        }
        match tool {
            Tool::Merge => self.merge_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Info => self.info_view.update(cx, |v, cx| {
                v.set_picked(first);
                cx.notify();
            }),
            Tool::Validate => self.validate_view.update(cx, |v, cx| {
                v.set_picked(first);
                cx.notify();
            }),
            Tool::Split => self.split_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Rotate => self.rotate_view.update(cx, |v, cx| {
                v.add_files(files, cx);
                cx.notify();
            }),
            Tool::Extract => self.extract_view.update(cx, |v, cx| {
                v.add_files(files, cx);
                cx.notify();
            }),
            Tool::Organize => self.organize_view.update(cx, |v, cx| {
                v.add_files(files, cx);
                cx.notify();
            }),
            Tool::Attachments => self.attachments_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Overlay => self.overlay_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Encrypt => self.encrypt_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Decrypt => self.decrypt_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::Optimize => self.optimize_view.update(cx, |v, cx| {
                v.add_files(files);
                cx.notify();
            }),
            Tool::DeepInspect => self.inspect_view.update(cx, |v, cx| {
                v.set_picked(first);
                cx.notify();
            }),
            Tool::Metadata => self.metadata_view.update(cx, |v, cx| {
                v.set_picked(first, cx);
                cx.notify();
            }),
            Tool::Render => self.render_view.update(cx, |v, cx| {
                v.set_picked(first);
                cx.notify();
            }),
            Tool::Home | Tool::Settings => {}
        }
        cx.notify();
    }

    /// Shared OS-file-drop handler: routes dropped PDFs to the active tool.
    fn drop_handler(
        entity: Entity<Self>,
    ) -> impl Fn(&ExternalPaths, &mut Window, &mut gpui_kit::App) + 'static {
        move |paths, _, cx| {
            let pdfs = pdf_paths(paths);
            if pdfs.is_empty() {
                // Non-PDF drops used to vanish silently; say why nothing happened.
                if !paths.paths().is_empty() {
                    toast(
                        cx,
                        i18n::tr(
                            "Only PDF files can be opened here.",
                            "يمكن فتح ملفات PDF فقط هنا.",
                        ),
                        false,
                    );
                }
                return;
            }
            entity.update(cx, |view, cx| {
                if view.tool == Tool::Home {
                    // Ask which tool should open the dropped files.
                    view.pending_drop = Some(pdfs);
                } else {
                    let tool = view.tool;
                    view.deliver(tool, pdfs, cx);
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
                            .min_w_0()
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
        // Persist window bounds (debounced) so the next launch restores them.
        let wb = window.bounds();
        if self.last_saved_bounds != Some(wb) && self.last_bounds_save.elapsed() > Duration::from_millis(800) {
            self.last_saved_bounds = Some(wb);
            self.last_bounds_save = Instant::now();
            // Persist off the UI thread: the locked load-modify-save touches
            // disk and must not stall rendering.
            let (x, y, w, h) = (
                f32::from(wb.origin.x),
                f32::from(wb.origin.y),
                f32::from(wb.size.width),
                f32::from(wb.size.height),
            );
            cx.spawn(async move |_, cx| {
                let _ = cx
                    .background_executor()
                    .spawn(async move {
                        let _ = config::update_settings(|s| {
                            s.window = Some(config::WindowState { x, y, width: w, height: h });
                        });
                    })
                    .await;
            })
            .detach();
        }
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

        // Draggable workspace scrollbar thumb (always visible when content overflows).
        let viewport_h = f32::from(window.viewport_size().height);
        let scrollbar = (viewport_h > 0.0).then(|| {
            let down_entity = entity.clone();
            scroll_thumb(
                "workspace-scrollbar-thumb",
                scrollbar_track(viewport_h),
                &self.scroll_handle,
                move |e, _, cx| {
                    cx.stop_propagation();
                    let y = f32::from(e.position.y);
                    down_entity.update(cx, |v, _cx| {
                        v.scrollbar_drag = Some((y, -f32::from(v.scroll_handle.offset().y)));
                    });
                },
            )
        }).flatten();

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
            .on_action(cx.listener(Self::on_palette_enter))
            .on_action(cx.listener(Self::on_palette_up))
            .on_action(cx.listener(Self::on_palette_down))
            .on_action(cx.listener(Self::on_focus_next))
            .on_action(cx.listener(Self::on_focus_prev));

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
        // Pinned header: stays put while the tool body scrolls beneath it.
        // No hairline divider below it any more — the header band's own
        // border is the separator, so the pinned footprint stays ~the same.
        main_col = main_col.child(
            div().px_8().pt_4().flex().flex_row().justify_center().child(
                div()
                    .w_full()
                    .max_w(px(900.0))
                    .when(is_ar, |d| d.ml_auto())
                    .flex()
                    .flex_col()
                    .child(self.page_header()),
            ),
        );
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
                            div().px_8().py_4().flex().flex_row().justify_center().child(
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
        let drag_entity = entity.clone();
        let drag_end_entity = entity.clone();
        root.on_mouse_move(move |e, window, cx| {
            let y = f32::from(e.position.y);
            let dragging = e.dragging();
            let viewport_h = f32::from(window.viewport_size().height);
            drag_entity.update(cx, |v, cx| {
                // Interrupted gesture (released outside the window, focus
                // lost): the mouse-up never arrived — end the drag instead
                // of scrolling on the next plain hover.
                if !dragging {
                    v.scrollbar_drag = None;
                    return;
                }
                let Some((start_y, start_cur)) = v.scrollbar_drag else { return };
                if viewport_h <= 0.0 {
                    return;
                }
                let max_off = f32::from(v.scroll_handle.max_offset().y);
                let track = scrollbar_track(viewport_h);
                let Some((thumb_h, _)) = thumb_geometry(track, max_off, start_cur) else { return };
                let new_cur = thumb_drag_offset(start_cur, start_y, y, max_off, track - thumb_h);
                let x = v.scroll_handle.offset().x;
                v.scroll_handle.set_offset(Point { x, y: px(-new_cur) });
                cx.notify();
            });
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            drag_end_entity.update(cx, |v, _cx| v.scrollbar_drag = None);
        })
        .child(crate::presentation::titlebar::titlebar(
            entity.clone(),
            self.sidebar_collapsed,
            if vw >= px(980.0) { 320.0 } else { 200.0 },
        ))
        .child(row)
        .on_drop::<ExternalPaths>(Self::drop_handler(drop_entity))
        .when(self.show_palette, |r| r.child(self.palette_overlay(cx)))
        .when(self.pending_drop.is_some(), |r| {
            r.child(self.drop_picker_overlay(cx))
        })
        .when(!drain_toasts().is_empty(), |r| r.child(self.toasts_overlay()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ProcessOutput;
    use crate::infrastructure::config::Settings;
    use crate::domain::error::AppResult;

    struct FakeEngine;

    impl PdfEngine for FakeEngine {
        fn run(&self, _op: &crate::domain::operation::Operation) -> AppResult<ProcessOutput> {
            Ok(ProcessOutput {
                exit_code: 0,
                stdout: String::new(),
                stdout_bytes: Vec::new(),
                stderr: String::new(),
            })
        }
        fn version(&self) -> (u32, u32, u32) {
            (12, 0, 0)
        }
        fn executable(&self) -> &std::path::Path {
            std::path::Path::new("fake-qpdf")
        }
    }

    fn settings(preset: Option<&str>, system: Option<bool>) -> Settings {
        Settings {
            accent_preset: preset.map(str::to_owned),
            accent_system: system,
            ..Settings::default()
        }
    }

    #[test]
    fn system_accent_only_when_effective_preset_is_system() {
        // Named preset wins (mirrors ShellView::new): violet + legacy flag off.
        assert!(!wants_system_accent(&settings(Some("violet"), Some(false))));
        assert!(!wants_system_accent(&settings(Some("violet"), Some(true))));
        assert!(wants_system_accent(&settings(Some("system"), Some(false))));
        // No preset: the legacy follow-system flag decides.
        assert!(wants_system_accent(&settings(None, Some(true))));
        assert!(!wants_system_accent(&settings(None, Some(false))));
        assert!(!wants_system_accent(&settings(None, None)));
    }

    #[test]
    fn adopt_engine_fills_missing_and_reports_missing() {
        let found: Option<Arc<dyn PdfEngine>> = Some(Arc::new(FakeEngine));
        let mut current: Option<Arc<dyn PdfEngine>> = None;
        assert!(!adopt_engine(&mut current, found.clone()));
        assert!(current.is_some());
    }

    #[test]
    fn adopt_engine_does_not_clobber_settings_applied_engine() {
        let existing: Option<Arc<dyn PdfEngine>> = Some(Arc::new(FakeEngine));
        let mut current = existing.clone();
        assert!(!adopt_engine(&mut current, None));
        assert!(current.is_some(), "startup check must not clear a user-applied engine");
    }

    #[test]
    fn adopt_engine_reports_missing_when_still_absent() {
        let mut current: Option<Arc<dyn PdfEngine>> = None;
        assert!(adopt_engine(&mut current, None));
        assert!(current.is_none());
    }

    #[test]
    fn scrollbar_track_subtracts_chrome_and_floors_at_40() {
        // Thumb geometry/drag math is covered by the shared ui tests.
        assert_eq!(super::scrollbar_track(664.0), 600.0);
        assert_eq!(super::scrollbar_track(80.0), 40.0);
        assert_eq!(super::scrollbar_track(0.0), 40.0);
    }
}
