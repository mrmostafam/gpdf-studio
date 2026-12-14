use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Entity, FontWeight, MouseButton, WindowControlArea};

use crate::presentation::i18n;
use crate::presentation::shell::{ShellView, TogglePalette};
use crate::presentation::theme::Theme;

pub fn titlebar(entity: Entity<ShellView>, sidebar_collapsed: bool, search_width: f32) -> impl IntoElement {
    let is_ar = i18n::is_ar();
    let toggle_entity = entity.clone();

    let mut brand = div().flex().items_center().gap_2();
    brand = if is_ar { brand.flex_row_reverse() } else { brand.flex_row() };
    brand = brand
        .child(
            div()
                .id("sidebar-collapse-btn")
                .w(px(28.0))
                .h(px(28.0))
                .rounded_md()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(Theme::text_muted()))
                .hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text())))
                .tooltip(|_, cx| {
                    crate::presentation::components::button::show_tooltip(
                        i18n::tr("Toggle sidebar", "إظهار/إخفاء القائمة الجانبية"),
                        cx,
                    )
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    toggle_entity.update(cx, |v, cx| {
                        v.toggle_sidebar();
                        cx.notify();
                    });
                })
                .child(Icon::new(IconName::PanelLeft).size(px(16.0))),
        )
        .child(gpui_kit::img(Theme::logo_path()).w(px(28.0)).h(px(28.0)).flex_none())
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(Theme::text()))
                .child("GPDF Studio"),
        )
        .when(sidebar_collapsed, |d| d);

    let mut search_pill = div()
        .id("win-search")
        .w(px(search_width))
        .px_3()
        .py(px(5.0))
        .rounded_full()
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2()
        .bg(rgb(Theme::input_bg()))
        .border_1()
        .border_color(rgb(Theme::border_strong()))
        .text_xs()
        .text_color(rgb(Theme::text_muted()))
        .hover(|s| {
            s.bg(rgb(Theme::hover_bg()))
                .border_color(rgb(Theme::accent()))
                .text_color(rgb(Theme::text()))
        })
        .on_mouse_up(MouseButton::Left, {
            let entity = entity.clone();
            move |_, window, cx| {
                entity.update(cx, |v, cx| {
                    v.on_toggle_palette(&TogglePalette, window, cx);
                });
            }
        });
    search_pill = if is_ar {
        search_pill.flex_row_reverse()
    } else {
        search_pill.flex_row()
    };
    search_pill = search_pill
        .child(Icon::new(IconName::Search).size(px(13.0)))
        .child(i18n::tr("Search tools…", "ابحث في الأدوات…"))
        .child(div().flex_1())
        .child(
            div()
                .px_1p5()
                .py(px(1.0))
                .rounded_sm()
                .bg(rgba(Theme::with_alpha(Theme::border_strong(), 0x55)))
                .text_xs()
                .text_color(rgb(Theme::text_muted()))
                .child("Ctrl+K"),
        );

    let mut win_controls = div().flex().h_full().items_center();
    win_controls = if is_ar {
        win_controls.flex_row_reverse()
    } else {
        win_controls.flex_row()
    };
    win_controls = win_controls
        .child(
            div()
                .id("win-min")
                .h_full()
                .px_3p5()
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .window_control_area(WindowControlArea::Min)
                .text_color(rgb(Theme::text_muted()))
                .hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text())))
                .on_mouse_up(MouseButton::Left, |_, window, _| window.minimize_window())
                .child(Icon::new(IconName::Minus).size(px(15.0))),
        )
        .child(
            div()
                .id("win-max")
                .h_full()
                .px_3p5()
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .window_control_area(WindowControlArea::Max)
                .text_color(rgb(Theme::text_muted()))
                .hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text())))
                .on_mouse_up(MouseButton::Left, {
                    let entity = entity.clone();
                    move |_, window, cx| {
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
                .child(Icon::new(IconName::Square).size(px(13.0))),
        )
        .child(
            div()
                .id("win-close")
                .h_full()
                .px_3p5()
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .window_control_area(WindowControlArea::Close)
                .text_color(rgb(Theme::text_muted()))
                .hover(|s| s.bg(rgb(Theme::error())).text_color(rgb(0xffffff)))
                .on_mouse_up(MouseButton::Left, |_, _, cx| cx.quit())
                .child(Icon::new(IconName::X).size(px(15.0))),
        );

    let mut bar = div()
        .h(px(42.0))
        .flex()
        .items_center()
        .pl_3()
        .gap_2()
        .bg(rgb(Theme::sidebar_bg()))
        .border_b_1()
        .border_color(rgb(Theme::border()));
    bar = if is_ar {
        bar.flex_row_reverse().pr_3()
    } else {
        bar.flex_row()
    };

    bar.child(brand)
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
        .child(search_pill)
        .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
        .child(win_controls)
}
