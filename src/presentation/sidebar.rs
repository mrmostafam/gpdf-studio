use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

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
        Tool::Encrypt => IconName::Lock,
        Tool::Decrypt => IconName::LockOpen,
        Tool::Optimize => IconName::Gauge,
        Tool::Info => IconName::Info,
        Tool::Validate => IconName::ShieldCheck,
        Tool::DeepInspect => IconName::FileSearch,
        Tool::Settings => IconName::Settings,
    })
}

pub fn sidebar_item(entity: Entity<ShellView>, tool: Tool, selected: bool, compact: bool) -> impl IntoElement {
    let mut item = div()
        .id(tool.title())
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .bg(if selected { rgb(Theme::panel_bg()) } else { rgb(Theme::sidebar_bg()) })
        .text_color(if selected { rgb(Theme::text()) } else { rgb(Theme::text_muted()) })
        .hover(|s| s.bg(rgb(Theme::hover_bg())))
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        });
    if compact {
        item = item
            .justify_center()
            .px_0()
            .child(
                div()
                    .w(px(32.0))
                    .h(px(32.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if selected { gpui_kit::rgba(Theme::accent_tint()) } else { rgb(Theme::sidebar_bg()) })
                    .child(
                        tool_icon(tool)
                            .size(px(18.0))
                            .text_color(rgb(if selected { Theme::accent() } else { Theme::text_muted() })),
                    ),
            );
    } else {
        item = item
            .px_3()
            .child(
                div()
                    .w(px(28.0))
                    .h(px(28.0))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if selected { gpui_kit::rgba(Theme::accent_tint()) } else { rgb(Theme::sidebar_bg()) })
                    .child(
                        tool_icon(tool)
                            .size(px(16.0))
                            .text_color(rgb(if selected { Theme::accent() } else { Theme::text_muted() })),
                    ),
            )
            .child(crate::presentation::i18n::tool_title(tool));
    }
    item
}


pub fn chip(entity: Entity<ShellView>, tool: Tool, selected: bool) -> impl IntoElement {
    div()
        .id(format!("chip-{}", tool.title()))
        .px_3()
        .py_1()
        .rounded_full()
        .cursor_pointer()
        .flex_none()
        .bg(if selected { rgb(Theme::accent()) } else { rgb(Theme::panel_bg()) })
        .border_1()
        .border_color(if selected { rgb(Theme::accent()) } else { rgb(Theme::border()) })
        .text_color(if selected { rgb(0xffffff) } else { rgb(Theme::text_muted()) })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        })
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(tool_icon(tool).size(px(14.0)).text_color(rgb(if selected { 0xffffff } else { Theme::text_muted() })))
        .child(crate::presentation::i18n::tool_title(tool))
}

