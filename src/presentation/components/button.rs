use gpui_kit::{div, prelude::*, rgb, App, MouseButton, MouseUpEvent, Window};

use crate::presentation::theme::Theme;

/// Clickable button. `id` must be unique within the view (GPUI element ids).
/// Handler receives the mouse-up event (GPUI 0.3 style).
pub fn button(
    id: impl Into<String>,
    label: impl Into<String>,
    primary: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if primary { Theme::accent() } else { Theme::panel_bg() };
    let el = div()
        .id(id.into())
        .px_4()
        .py_2()
        .rounded_md();
    let el = if primary { el.shadow_sm() } else { el };
    el
        .bg(rgb(bg))
        .border_1()
        .border_color(if primary { rgb(Theme::accent()) } else { rgb(Theme::border()) })
        .text_color(rgb(if primary { 0xffffff } else { Theme::text() }))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(if primary { Theme::accent_hover() } else { Theme::hover_bg() })))
        .on_mouse_up(MouseButton::Left, on_click)
        .child(label.into())
}
