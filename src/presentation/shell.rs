use std::sync::Arc;

use gpui::{div, prelude::*, px, rgb, Context, Entity, MouseButton, Render, Window};

use crate::application::{engine_handle, EngineHandle, PdfEngine};
use crate::infrastructure::config;
use crate::infrastructure::qpdf::{QpdfEngine, StdRunner};
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;
use crate::presentation::views::{AttachmentsView, DecryptView, EncryptView, ExtractView, InfoView, InspectView, MergeView, OptimizeView, OrganizeView, OverlayView, RotateView, SettingsView, SplitView, ValidateView};

/// Root view: sidebar navigation + workspace.
pub struct ShellView {
    tool: Tool,
    engine: EngineHandle,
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
        let engine: Option<Arc<dyn PdfEngine>> = QpdfEngine::new(
            settings.qpdf_path.as_deref(),
            Arc::new(StdRunner),
        )
        .ok()
        .map(|e| Arc::new(e) as _);
        let handle = engine_handle(engine);
        Self {
            tool: Tool::Home,
            engine: handle.clone(),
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

    fn tool_card(entity: Entity<Self>, tool: Tool, index: usize) -> impl IntoElement {
        div()
            .id(format!("home-{}", tool.title()))
            .flex_1()
            .p_4()
            .rounded_md()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(Theme::accent())))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |view, cx| {
                    view.tool = tool;
                    cx.notify();
                });
            })
            .child(
                div().flex().flex_row().items_center()
                    .child(div().text_sm().text_color(rgb(Theme::accent())).child(format!("{:02}", index + 1)))
                    .child(div().flex_1())
                    .child(div().text_color(rgb(Theme::text_muted())).child("→")),
            )
            .child(div().mt_2().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(tool)))
            .child(div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tool_description(tool)))
    }

    fn home(&self, cx: &mut Context<Self>) -> gpui::Div {
        let entity = cx.entity();
        let tools: Vec<Tool> = Tool::ALL
            .iter()
            .copied()
            .filter(|t| !matches!(t, Tool::Home | Tool::Settings))
            .collect();
        let mut grid = div().flex().flex_col().gap_3().max_w(px(900.0));
        for (i, row) in tools.chunks(3).enumerate() {
            let mut r = div().flex().flex_row().gap_3();
            for (j, t) in row.iter().enumerate() {
                r = r.child(Self::tool_card(entity.clone(), *t, i * 3 + j));
            }
            grid = grid.child(r);
        }
        grid
    }

    fn sidebar_item(entity: Entity<Self>, tool: Tool, selected: bool) -> impl IntoElement {
        div()
            .id(tool.title())
            .px_3()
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
                    view.tool = tool;
                    cx.notify();
                });
            })
            .child(
                div()
                    .w(px(3.0))
                    .h(px(16.0))
                    .rounded_full()
                    .bg(if selected { rgb(Theme::accent()) } else { rgb(Theme::sidebar_bg()) }),
            )
            .child(crate::presentation::i18n::tool_title(tool))
    }

    fn workspace(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_2xl().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(self.tool)))
            .child(div().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tool_description(self.tool)))
            .child(div().h(px(1.0)).w_full().bg(rgb(Theme::border())));

        if self.tool == Tool::Home {
            page = page.child(self.home(cx));
        } else if self.tool == Tool::Info {
            page = page.child(self.info_view.clone());
        } else if self.tool == Tool::Validate {
            page = page.child(self.validate_view.clone());
        } else if self.tool == Tool::Merge {
            page = page.child(self.merge_view.clone());
        } else if self.tool == Tool::Split {
            page = page.child(self.split_view.clone());
        } else if self.tool == Tool::Rotate {
            page = page.child(self.rotate_view.clone());
        } else if self.tool == Tool::Extract {
            page = page.child(self.extract_view.clone());
        } else if self.tool == Tool::Attachments {
            page = page.child(self.attachments_view.clone());
        } else if self.tool == Tool::Overlay {
            page = page.child(self.overlay_view.clone());
        } else if self.tool == Tool::Organize {
            page = page.child(self.organize_view.clone());
        } else if self.tool == Tool::Encrypt {
            page = page.child(self.encrypt_view.clone());
        } else if self.tool == Tool::Decrypt {
            page = page.child(self.decrypt_view.clone());
        } else if self.tool == Tool::Optimize {
            page = page.child(self.optimize_view.clone());
        } else if self.tool == Tool::DeepInspect {
            page = page.child(self.inspect_view.clone());
        } else {
            page = page.child(self.settings_view.clone());
        }
        page
    }
}

impl Render for ShellView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let mut nav_items: Vec<gpui::AnyElement> = Vec::new();
        let mut prev_section = "";
        for t in Tool::ALL {
            let section = t.section();
            if !section.is_empty() && section != prev_section {
                nav_items.push(
                    div()
                        .mt_4()
                        .mb_1()
                        .px_3()
                        .text_xs()
                        .text_color(rgb(Theme::text_muted()))
                        .child(section)
                        .into_any_element(),
                );
            }
            prev_section = section;
            nav_items.push(Self::sidebar_item(entity.clone(), t, t == self.tool).into_any_element());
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
        let root = Theme::app_bg().flex();
        let root = if crate::presentation::i18n::is_ar() {
            root.flex_row_reverse()
        } else {
            root.flex_row()
        };
        root.child(
                div()
                    .w(px(230.0))
                    .h_full()
                    .bg(rgb(Theme::sidebar_bg()))
                    .border_r_1()
                    .border_color(rgb(Theme::border()))
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div().flex().flex_row().items_center().gap_3().mb_5()
                            .child(
                                div().w(px(32.0)).h(px(32.0)).rounded_lg()
                                    .bg(rgb(Theme::accent()))
                                    .flex().items_center().justify_center()
                                    .text_color(rgb(0xffffff))
                                    .child("G"),
                            )
                            .child(
                                div().flex().flex_col()
                                    .child(div().text_color(rgb(Theme::text())).child("GPDF Studio"))
                                    .child(div().text_xs().text_color(rgb(Theme::text_muted())).child("PDF Toolkit")),
                            ),
                    )
                    .children(nav_items)
                    .child(div().flex_1())
                    .child(
                        div().flex().flex_row().items_center().gap_2()
                            .px_3().py_2().rounded_md()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1().border_color(rgb(Theme::border()))
                            .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(qpdf_status.0)))
                            .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(qpdf_status.1)),
                    ),
            )
            .child(
                div()
                    .id("workspace-scroll")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .child(div().p_8().child(self.workspace(cx))),
            )
    }
}
