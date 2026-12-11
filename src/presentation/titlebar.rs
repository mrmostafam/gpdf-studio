use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton, WindowControlArea};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::shell::{ShellView, TogglePalette};
use crate::presentation::theme::Theme;

pub fn titlebar(entity: Entity<ShellView>) -> impl IntoElement {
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

