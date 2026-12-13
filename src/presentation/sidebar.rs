use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Entity, FontWeight};

use crate::presentation::i18n;
use crate::presentation::shell::ShellView;
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;

pub fn tool_icon(tool: Tool) -> Icon {
    Icon::new(match tool {
        Tool::Home => IconName::House,
        Tool::Merge => IconName::Merge,
        Tool::Split => IconName::Split,
        Tool::Extract => IconName::Scissors,
        Tool::Organize => IconName::Layers,
        Tool::Attachments => IconName::Paperclip,
        Tool::Overlay => IconName::Stamp,
        Tool::Rotate => IconName::RotateCw,
        Tool::Render => IconName::Image,
        Tool::Encrypt => IconName::Lock,
        Tool::Decrypt => IconName::LockOpen,
        Tool::Optimize => IconName::Gauge,
        Tool::Info => IconName::Info,
        Tool::Validate => IconName::ShieldCheck,
        Tool::DeepInspect => IconName::FileSearch,
        Tool::Metadata => IconName::Tag,
        Tool::Settings => IconName::Settings,
    })
}

pub fn sidebar_item(
    entity: Entity<ShellView>,
    tool: Tool,
    selected: bool,
    compact: bool,
) -> impl IntoElement {
    let is_ar = i18n::is_ar();
    let accent = tool.category_accent();
    let mut item = div()
        .id(format!("nav-{}", tool.title()))
        .relative()
        .py(px(5.0))
        .rounded_md()
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_2p5()
        .border_1()
        .border_color(if selected {
            rgb(Theme::border())
        } else {
            rgba(0x00000000)
        })
        .bg(if selected {
            rgb(Theme::panel_bg())
        } else {
            rgba(0x00000000)
        })
        .text_sm()
        .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(rgb(if selected {
            Theme::text()
        } else {
            Theme::text_muted()
        }))
        .hover(|s| {
            s.bg(rgb(Theme::hover_bg()))
                .text_color(rgb(Theme::text()))
        })
        .on_click(move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        });

    if compact {
        let label = i18n::tool_title(tool);
        item = item
            .flex_row()
            .justify_center()
            .px_0()
            .child(
                div()
                    .id(format!("nav-tile-{}", tool.title()))
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if selected {
                        rgba(Theme::with_alpha(accent, 0x2e))
                    } else {
                        rgba(0x00000000)
                    })
                    .tooltip(move |_, cx| {
                        crate::presentation::components::button::show_tooltip(label.clone(), cx)
                    })
                    .child(tool_icon(tool).size(px(16.0)).text_color(rgb(if selected {
                        accent
                    } else {
                        Theme::text_muted()
                    }))),
            );
    } else {
        item = if is_ar {
            item.flex_row_reverse().px_2p5()
        } else {
            item.flex_row().px_2p5()
        };
        item = item
            .when(selected, |d| {
                d.child(
                    div()
                        .w(px(3.0))
                        .h(px(16.0))
                        .rounded_full()
                        .bg(rgb(accent)),
                )
            })
            .child(
                div()
                    .w(px(24.0))
                    .h(px(24.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .bg(if selected {
                        rgba(Theme::with_alpha(accent, 0x28))
                    } else {
                        rgba(0x00000000)
                    })
                    .child(tool_icon(tool).size(px(14.0)).text_color(rgb(if selected {
                        accent
                    } else {
                        Theme::text_muted()
                    }))),
            )
            .child(div().flex_1().min_w_0().child(i18n::tool_title(tool)));
    }
    item
}

pub fn chip(entity: Entity<ShellView>, tool: Tool, selected: bool) -> impl IntoElement {
    let mut c = div()
        .id(format!("chip-{}", tool.title()))
        .px_3()
        .py_1()
        .rounded_full()
        .cursor_pointer()
        .flex_none()
        .text_xs()
        .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .bg(if selected {
            rgb(Theme::accent())
        } else {
            rgb(Theme::control_bg())
        })
        .border_1()
        .border_color(if selected {
            rgb(Theme::accent())
        } else {
            rgb(Theme::border_strong())
        })
        .text_color(rgb(if selected {
            Theme::on_accent()
        } else {
            Theme::text_muted()
        }))
        .on_click(move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        })
        .flex()
        .items_center()
        .gap_1p5();
    c = if i18n::is_ar() { c.flex_row_reverse() } else { c.flex_row() };
    c.child(
        tool_icon(tool)
            .size(px(13.0))
            .text_color(rgb(if selected { Theme::on_accent() } else { Theme::text_muted() })),
    )
    .child(i18n::tool_title(tool))
}
