use std::path::PathBuf;

use gpui_kit::{div, prelude::*, rgb, App, MouseUpEvent, Window};

use crate::presentation::components::button::button;
use crate::presentation::theme::Theme;

/// Label + selected-path display + Browse button (dialog opened by caller).
pub fn file_row(
    label: &str,
    path: Option<&PathBuf>,
    placeholder: &str,
    on_browse: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let shown = path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| placeholder.to_string());
    let color = if path.is_some() { Theme::text() } else { Theme::text_muted() };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(label.to_string()))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(Theme::panel_bg()))
                        .border_1()
                        .border_color(rgb(Theme::border()))
                        .text_color(rgb(color))
                        .child(shown),
                )
                .child(button("browse", "Browse…", false, on_browse)),
        )
}
