use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, rgba, App, ClickEvent, FontWeight, StatefulInteractiveElement, Window,
};

use crate::presentation::theme::Theme;

/// Dashed drop zone: click opens the picker; OS file drops are routed
/// centrally by the shell (see `ShellView::drop_handler`).
pub fn drop_zone(
    id: &str,
    label: String,
    sublabel: String,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.to_string())
        .w_full()
        .py_8()
        .px_6()
        .rounded_xl()
        .border_1()
        .border_dashed()
        .border_color(rgba(Theme::with_alpha(Theme::accent(), 0x73)))
        .bg(rgba(Theme::accent_tint_soft()))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgba(Theme::accent_tint()))
                .border_color(rgba(Theme::with_alpha(Theme::accent(), 0xa6)))
        })
        // on_click (not on_mouse_up): external drops synthesize a MouseUp with no
        // preceding MouseDown inside the app, which must not open the picker.
        .on_click(on_click)
        .child(
            div()
                .w(px(48.0))
                .h(px(48.0))
                .rounded_full()
                .bg(rgba(Theme::accent_tint()))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::FileDown)
                        .size(px(24.0))
                        .text_color(rgb(Theme::accent())),
                ),
        )
        .child(
            div()
                .mt_1()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(Theme::text()))
                .child(label),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(Theme::text_muted()))
                .child(sublabel),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(Theme::text_dim()))
                .child(crate::presentation::i18n::tr(
                    "Your original is never modified — the result is saved as a new file.",
                    "لا يتغيّر ملفك الأصلي أبدًا — تُحفظ النتيجة في ملف جديد.",
                )),
        )
}
