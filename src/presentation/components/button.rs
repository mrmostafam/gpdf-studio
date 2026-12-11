use gpui::{div, prelude::*, rgb, App, MouseButton, MouseUpEvent, Window};

use crate::presentation::theme::Theme;

/// Clickable button. `id` must be unique within the view (GPUI element ids).
/// Handler receives the mouse-up event (GPUI 0.3 style).
pub fn button(
    id: impl Into<String>,
    label: impl Into<String>,
    primary: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if primary { Theme::ACCENT } else { Theme::PANEL_BG };
    div()
        .id(id.into())
        .px_4()
        .py_2()
        .rounded_md()
        .bg(rgb(bg))
        .border_1()
        .border_color(if primary { rgb(Theme::ACCENT) } else { rgb(Theme::BORDER) })
        .text_color(rgb(Theme::TEXT))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(Theme::ACCENT)))
        .on_mouse_up(MouseButton::Left, on_click)
        .child(label.into())
}
