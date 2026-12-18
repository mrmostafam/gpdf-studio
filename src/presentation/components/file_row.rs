use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, App, FontWeight, MouseUpEvent, Window};

use crate::presentation::components::button::{button_with_icon, button_with_icon_state, icon_button_state};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

/// Suggested output path next to `input`: `<stem>-<suffix>.pdf`.
pub fn suggest_output(input: &Path, suffix: &str) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "output".into());
    let name = format!("{stem}-{suffix}.pdf");
    match input.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(name),
        _ => PathBuf::from(name),
    }
}

/// Format byte count into human-readable units.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn file_size_label(path: &Path) -> Option<String> {
    std::fs::metadata(path).ok().map(|m| format_bytes(m.len()))
}

/// Selected input PDF card showing file name, directory, file size, Change, and Clear buttons.
/// While `busy` (an operation is running on this file) Change/Clear are inert
/// so the file cannot be swapped under the in-flight run.
pub fn picked_file_card(
    id: &str,
    label: impl AsRef<str>,
    path: &PathBuf,
    busy: bool,
    on_change: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    on_clear: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let name = if i18n::is_ar() {
        crate::presentation::arabic_shape::visual(&name)
    } else {
        name
    };
    let dir = path
        .parent()
        .map(|p| p.display().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_default();
    let dir = if i18n::is_ar() {
        crate::presentation::arabic_shape::visual(&dir)
    } else {
        dir
    };
    let size_badge = file_size_label(path);
    let is_ar = i18n::is_ar();

    let mut row = div().flex().items_center().gap_3();
    row = if is_ar { row.flex_row_reverse() } else { row.flex_row() };

    let mut meta = div().flex().items_center().gap_2();
    meta = if is_ar { meta.flex_row_reverse() } else { meta.flex_row() };
    if let Some(sz) = size_badge {
        meta = meta.child(
            div()
                .px_2()
                .py(px(1.0))
                .rounded_sm()
                .bg(rgba(Theme::accent_tint()))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(Theme::accent()))
                .child(sz),
        );
    }
    if !dir.is_empty() {
        // Long paths must shrink/wrap inside the card, not push buttons out.
        meta = meta.child(div().flex_1().min_w_0().text_xs().text_color(rgb(Theme::text_dim())).child(dir));
    }

    Theme::panel()
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(Theme::text_muted()))
                .child(label.as_ref().to_string()),
        )
        .child(
            row.child(
                div()
                    .w(px(38.0))
                    .h(px(38.0))
                    .rounded_lg()
                    .bg(rgba(Theme::accent_tint()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(Icon::new(IconName::FileText).size(px(18.0)).text_color(rgb(Theme::accent()))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .when(is_ar, |d| d.items_end())
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(Theme::text()))
                            .child(name),
                    )
                    .child(meta),
            )
            .child(button_with_icon_state(
                format!("{id}-change"),
                Icon::new(IconName::FolderOpen),
                i18n::tr("Change…", "تغيير…"),
                false,
                busy,
                on_change,
            ))
            .child(icon_button_state(format!("{id}-clear"), IconName::X, true, busy, &i18n::tr("Clear", "مسح"), on_clear)),
        )
}

/// Label + selected-path display + Browse button (output / secondary file pickers).
pub fn file_row(
    label: impl AsRef<str>,
    path: Option<&PathBuf>,
    placeholder: impl AsRef<str>,
    on_browse: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    file_row_id("browse", label, path, placeholder, on_browse)
}

pub fn file_row_id(
    id: &str,
    label: impl AsRef<str>,
    path: Option<&PathBuf>,
    placeholder: impl AsRef<str>,
    on_browse: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let shown = path
        .map(|p| {
            let s = p.display().to_string();
            if i18n::is_ar() {
                crate::presentation::arabic_shape::visual(&s)
            } else {
                s
            }
        })
        .unwrap_or_else(|| placeholder.as_ref().to_string());
    let color = if path.is_some() { Theme::text() } else { Theme::text_dim() };
    let mut row = div().flex().items_center().gap_3();
    row = if i18n::is_ar() { row.flex_row_reverse() } else { row.flex_row() };

    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(Theme::text_muted()))
                .child(label.as_ref().to_string()),
        )
        .child(
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(Theme::input_bg()))
                    .border_1()
                    .border_color(rgb(Theme::border_strong()))
                    .text_sm()
                    .text_color(rgb(color))
                    .child(shown),
            )
            .child(button_with_icon(
                id.to_string(),
                Icon::new(IconName::FolderOpen),
                i18n::tr("Browse…", "استعراض…"),
                false,
                on_browse,
            )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggest_output_sits_next_to_input_with_suffix() {
        assert_eq!(
            suggest_output(Path::new("docs/report.pdf"), "merged"),
            PathBuf::from("docs/report-merged.pdf")
        );
        assert_eq!(
            suggest_output(Path::new("a.b.pdf"), "rotated"),
            PathBuf::from("a.b-rotated.pdf")
        );
        assert_eq!(suggest_output(Path::new("noext"), "x"), PathBuf::from("noext-x.pdf"));
    }

    #[test]
    fn format_bytes_scales_past_megabytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
        assert_eq!(format_bytes(1024u64 * 1024 * 1024 * 1024), "1.0 TB");
    }
}
