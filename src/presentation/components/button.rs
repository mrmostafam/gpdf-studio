use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, rgba, AnyView, App, Context, FontWeight, MouseButton, MouseUpEvent,
    Render, Window,
};

use crate::presentation::i18n;
use crate::presentation::theme::Theme;

/// Standard text button. Primary buttons use the accent fill; secondary use `control_bg`.
pub fn button(
    id: impl Into<String>,
    label: impl Into<String>,
    primary: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if primary { Theme::accent() } else { Theme::control_bg() };
    let border = if primary { Theme::accent() } else { Theme::border_strong() };
    let fg = if primary { Theme::on_accent() } else { Theme::text() };
    div()
        .id(id.into())
        .when(primary, |d| d.px_5().py_2p5())
        .when(!primary, |d| d.px_4().py_2())
        .rounded_md()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .when(primary, |d| d.shadow_sm())
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .text_color(rgb(fg))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(if primary { Theme::accent_hover() } else { Theme::hover_bg() })))
        .on_mouse_up(MouseButton::Left, on_click)
        .child(label.into())
}

/// Button with a leading icon (Browse…, Save, etc.), RTL-aware.
pub fn button_with_icon(
    id: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    primary: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    button_with_icon_state(id, icon, label, primary, false, on_click)
}

/// Primary execution button supporting disabled/running state.
pub fn action_button(
    id: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    running: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let shown_icon = if running { Icon::new(IconName::Loader) } else { icon };
    button_with_icon_state(id, shown_icon, label, true, running, on_click)
}

pub fn button_with_icon_state(
    id: impl Into<String>,
    icon: Icon,
    label: impl Into<String>,
    primary: bool,
    disabled: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if disabled {
        Theme::text_muted()
    } else if primary {
        Theme::on_accent()
    } else {
        Theme::text()
    };
    let mut el = div()
        .id(id.into())
        .when(primary, |d| d.px_5().py_2p5())
        .when(!primary, |d| d.px_4().py_2())
        .rounded_md()
        .flex()
        .when(i18n::is_ar(), |d| d.flex_row_reverse())
        .when(!i18n::is_ar(), |d| d.flex_row())
        .items_center()
        .justify_center()
        .gap_2()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .text_color(rgb(fg));

    if disabled {
        el = el
            .bg(rgba(Theme::with_alpha(Theme::control_bg(), 0xaa)))
            .border_color(rgb(Theme::border()))
            .cursor_default();
    } else {
        let bg = if primary { Theme::accent() } else { Theme::control_bg() };
        let border = if primary { Theme::accent() } else { Theme::border_strong() };
        el = el
            .when(primary, |d| d.shadow_sm())
            .bg(rgb(bg))
            .border_color(rgb(border))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(if primary { Theme::accent_hover() } else { Theme::hover_bg() })))
            .on_mouse_up(MouseButton::Left, on_click);
    }
    el.child(icon.size(px(15.0)).text_color(rgb(fg)))
        .child(label.into())
}

/// Small text bubble shown on hover (see `InteractiveElement::tooltip`).
pub struct TooltipText {
    text: String,
}

impl Render for TooltipText {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border_strong()))
            .shadow_md()
            .text_xs()
            .text_color(rgb(Theme::text()))
            .child(self.text.clone())
    }
}

/// Build a tooltip view (for `InteractiveElement::tooltip` closures).
pub fn show_tooltip(text: String, cx: &mut App) -> AnyView {
    cx.new(|_| TooltipText { text }).into()
}

/// Compact square icon button for list row actions (Up, Down, Delete, Clear, Copy).
/// `tooltip` is shown on hover.
pub fn icon_button(
    id: impl Into<String>,
    icon: IconName,
    danger: bool,
    tooltip: &str,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if danger { Theme::error() } else { Theme::text_muted() };
    let tooltip = tooltip.to_string();
    div()
        .id(id.into())
        .tooltip(move |_, cx| show_tooltip(tooltip.clone(), cx))
        .w(px(30.0))
        .h(px(30.0))
        .rounded_md()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(Theme::control_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .cursor_pointer()
        .hover(move |s| {
            if danger {
                s.bg(rgba(Theme::error_tint())).border_color(rgb(Theme::error()))
            } else {
                s.bg(rgb(Theme::hover_bg())).border_color(rgb(Theme::border_strong()))
            }
        })
        .on_mouse_up(MouseButton::Left, on_click)
        .child(Icon::new(icon).size(px(14.0)).text_color(rgb(fg)))
}

/// Modern pill toggle switch with label (replaces On/Off buttons).
pub fn toggle_switch(
    id: impl Into<String>,
    label: impl Into<String>,
    checked: bool,
    on_toggle: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let track_bg = if checked { Theme::accent() } else { Theme::control_bg() };
    let track_border = if checked { Theme::accent() } else { Theme::border_strong() };
    let thumb_bg = if checked { 0xffffff } else { Theme::text_muted() };
    let mut row = div()
        .id(id.into())
        .w_full()
        .py_1()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .cursor_pointer()
        .on_mouse_up(MouseButton::Left, on_toggle);
    row = if i18n::is_ar() {
        row.flex_row_reverse()
    } else {
        row.flex_row()
    };
    row.child(div().text_sm().text_color(rgb(Theme::text())).child(label.into()))
        .child(
            div()
                .w(px(40.0))
                .h(px(22.0))
                .px(px(3.0))
                .rounded_full()
                .bg(rgb(track_bg))
                .border_1()
                .border_color(rgb(track_border))
                .flex()
                .flex_row()
                .items_center()
                .when(checked, |d| d.justify_end())
                .when(!checked, |d| d.justify_start())
                .child(div().w(px(14.0)).h(px(14.0)).rounded_full().bg(rgb(thumb_bg))),
        )
}

/// Segmented option pill (to be placed inside a `segmented_group` container).
pub fn segmented_option(
    id: impl Into<String>,
    label: impl Into<String>,
    selected: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px_3()
        .py_1p5()
        .rounded_md()
        .cursor_pointer()
        .text_sm()
        .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .bg(if selected { rgb(Theme::accent()) } else { rgba(0x00000000) })
        .text_color(rgb(if selected { Theme::on_accent() } else { Theme::text_muted() }))
        .when(!selected, |d| d.hover(|s| s.bg(rgb(Theme::hover_bg())).text_color(rgb(Theme::text()))))
        .on_mouse_up(MouseButton::Left, on_click)
        .child(label.into())
}

/// Recessed container wrapping multiple `segmented_option` pills.
pub fn segmented_group() -> gpui_kit::Div {
    div()
        .p_1()
        .rounded_lg()
        .bg(rgb(Theme::input_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .flex()
        .when(i18n::is_ar(), |d| d.flex_row_reverse())
        .when(!i18n::is_ar(), |d| d.flex_row())
        .items_center()
        .gap_1()
}
