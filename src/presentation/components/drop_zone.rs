use gpui_kit::{div, prelude::*, px, rgb, App, MouseButton, MouseUpEvent, Window};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::theme::Theme;

/// Dashed drop zone: click opens the picker; OS file drops are routed
/// centrally by the shell (see `ShellView::drop_handler`).
pub fn drop_zone(
    id: &str,
    label: String,
    sublabel: String,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.to_string())
        .w_full()
        .p_6()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(rgb(Theme::accent()))
        .bg(gpui_kit::rgba(Theme::accent_tint_soft()))
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .hover(|s| s.bg(rgb(Theme::hover_bg())))
        .on_mouse_up(MouseButton::Left, on_click)
        .child(
            Icon::new(IconName::FileDown)
                .size(px(34.0))
                .text_color(rgb(Theme::accent())),
        )
        .child(div().mt_1().text_color(rgb(Theme::text())).child(label))
        .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(sublabel))
}
