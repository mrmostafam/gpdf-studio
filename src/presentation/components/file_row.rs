use std::path::PathBuf;

use gpui_kit::{div, prelude::*, rgb, App, MouseUpEvent, Window};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::components::button::button_with_icon;
use crate::presentation::theme::Theme;

/// Label + selected-path display + Browse button (dialog opened by caller).
pub fn file_row(
    label: impl AsRef<str>,
    path: Option<&PathBuf>,
    placeholder: impl AsRef<str>,
    on_browse: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let shown = path
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| placeholder.as_ref().to_string());
    let color = if path.is_some() { Theme::text() } else { Theme::text_muted() };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().text_color(rgb(Theme::text_muted())).child(label.as_ref().to_string()))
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
                .child(button_with_icon(
                    "browse",
                    Icon::new(IconName::FolderOpen),
                    crate::presentation::i18n::tr("Browse…", "استعراض…"),
                    false,
                    on_browse,
                )),
        )
}
