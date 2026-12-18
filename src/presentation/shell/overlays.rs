//! Modal overlays: search palette (Ctrl+K), drop-file tool picker, and
//! their keyboard handlers. Split out of shell.rs; behavior unchanged.

use gpui_kit::{div, prelude::*, px, rgb, rgba, Context, Entity, FontWeight, MouseButton, Window};

use super::{ClosePalette, FocusNext, FocusPrev, PaletteDown, PaletteEnter, PaletteUp, TogglePalette};
use super::ShellView;
use crate::presentation::components::drop::drop_targets;
use crate::presentation::components::ui::icon_tile;
use crate::presentation::i18n;
use crate::presentation::sidebar::tool_icon;
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;

impl ShellView {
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
            self.palette_selected = 0;
            let handle = self.palette_input.read(cx).handle().clone();
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    pub(crate) fn on_close_palette(&mut self, _: &ClosePalette, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_palette || self.pending_drop.is_some() {
            self.show_palette = false;
            self.pending_drop = None;
            cx.notify();
        }
    }

    pub(crate) fn on_palette_enter(&mut self, _: &PaletteEnter, _: &mut Window, cx: &mut Context<Self>) {
        if !self.show_palette {
            return;
        }
        let tools = self.filtered_tools(cx);
        if let Some(tool) = tools.get(self.palette_selected.min(tools.len().saturating_sub(1))).copied() {
            self.pick_tool(tool, cx);
        }
    }

    pub(crate) fn on_focus_next(&mut self, _: &FocusNext, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_open() {
            return;
        }
        window.focus_next(cx);
    }

    pub(crate) fn on_focus_prev(&mut self, _: &FocusPrev, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_open() {
            return;
        }
        window.focus_prev(cx);
    }

    pub(crate) fn on_palette_up(&mut self, _: &PaletteUp, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_palette && self.palette_selected > 0 {
            self.palette_selected -= 1;
            cx.notify();
        }
    }

    pub(crate) fn on_palette_down(&mut self, _: &PaletteDown, _: &mut Window, cx: &mut Context<Self>) {
        if self.show_palette {
            let len = self.filtered_tools(cx).len();
            if len > 0 && self.palette_selected + 1 < len {
                self.palette_selected += 1;
                cx.notify();
            }
        }
    }

    /// One tool row shared by the search palette and the drop picker.
    fn tool_row(
        entity: Entity<Self>,
        tool: Tool,
        id_prefix: &str,
        selected: bool,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let is_ar = i18n::is_ar();
        let accent = tool.category_accent();
        let mut item = div()
            .id(format!("{id_prefix}-{}", tool.title()))
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2p5()
            .when(selected, |d| d.bg(rgb(Theme::hover_bg())))
            .hover(|s| s.bg(rgb(Theme::hover_bg())))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |v, cx| {
                    v.pick_tool(tool, cx);
                });
            });
        item = if is_ar {
            item.flex_row_reverse()
        } else {
            item.flex_row()
        };
        item.child(icon_tile(tool_icon(tool), accent, 26.0, 14.0, false))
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
    }

    pub(crate) fn palette_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let tools = self.filtered_tools(cx);
        let selected = self.palette_selected.min(tools.len().saturating_sub(1));
        let rows: Vec<_> = tools
            .iter()
            .enumerate()
            .map(|(i, t)| Self::tool_row(entity.clone(), *t, "palette", i == selected))
            .collect();

        div()
            .absolute()
            .inset_0()
            .bg(rgba(Theme::SCRIM))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, {
                let e = entity.clone();
                move |_, _, cx| {
                    e.update(cx, |v, cx| {
                        v.show_palette = false;
                        cx.notify();
                    });
                    cx.stop_propagation();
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
                            .on_scroll(|_, _, cx| cx.stop_propagation())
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
                                                    "No matching tools found. Try a different search, e.g. “merge”.",
                                                    "لم يتم العثور على أدوات مطابقة. جرّب بحثًا مختلفًا، مثل «دمج».",
                                                )),
                                        )
                                    })
                                    .children(rows),
                            ),
                    ),
            )
    }

    /// Tool picker shown after a drop on Home: choose which tool opens the files.
    pub(crate) fn drop_picker_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let is_ar = i18n::is_ar();
        let (n, first_name) = match self.pending_drop.as_deref() {
            Some([first, ..]) => (
                self.pending_drop.as_ref().map_or(0, Vec::len),
                first
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            _ => (0, String::new()),
        };
        let subtitle = if i18n::is_ar() {
            i18n::shape_if_ar(&format!("{n} ملف — {first_name}"))
        } else if n == 1 {
            format!("1 file dropped — {first_name}")
        } else {
            format!("{n} files dropped — {first_name}")
        };
        let mut list: Vec<gpui_kit::Stateful<gpui_kit::Div>> = Vec::new();
        for section in ["EDIT & ORGANIZE", "PROTECT & OPTIMIZE", "INSPECT"] {
            list.push(
                div()
                    .id(format!("drop-section-{section}"))
                    .mt_2()
                    .px_3()
                    .when(is_ar, |d| d.text_right())
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(Theme::text_dim()))
                    .child(i18n::section_title(section)),
            );
            for t in drop_targets()
                .into_iter()
                .filter(|t| t.section() == section)
            {
                list.push(Self::tool_row(entity.clone(), t, "drop-picker", false));
            }
        }
        let cancel_entity = entity.clone();
        div()
            .absolute()
            .inset_0()
            .bg(rgba(Theme::SCRIM))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                entity.update(cx, |v, cx| {
                    v.pending_drop = None;
                    cx.notify();
                });
                cx.stop_propagation();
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
                            .max_h(px(520.0))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .p_3()
                            .rounded_xl()
                            .bg(rgb(Theme::panel_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border_strong()))
                            .shadow_lg()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .when(is_ar, |d| d.items_end())
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(Theme::text()))
                                            .child(if n == 1 {
                                                i18n::tr(
                                                    "Choose a tool for the dropped file",
                                                    "اختر أداة لفتح الملف المُسقَط",
                                                )
                                            } else {
                                                i18n::tr(
                                                    "Choose a tool for the dropped files",
                                                    "اختر أداة لفتح الملفات المُسقَطة",
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(Theme::text_dim()))
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                div()
                                    .id("drop-picker-list")
                                    .mt_1()
                                    .max_h(px(360.0))
                                    .overflow_y_scroll()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(list),
                            )
                            .child(
                                div()
                                    .mt_2()
                                    .flex()
                                    .flex_row()
                                    .justify_center()
                                    .child(
                                        div()
                                            .id("drop-picker-cancel")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_md()
                                            .cursor_pointer()
                                            .text_sm()
                                            .text_color(rgb(Theme::text_muted()))
                                            .hover(|s| {
                                                s.bg(rgb(Theme::hover_bg()))
                                                    .text_color(rgb(Theme::text()))
                                            })
                                            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                                                cancel_entity.update(cx, |v, cx| {
                                                    v.pending_drop = None;
                                                    cx.notify();
                                                });
                                            })
                                            .child(i18n::tr("Cancel", "إلغاء")),
                                    ),
                            ),
                    ),
            )
    }
}
