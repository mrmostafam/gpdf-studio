use gpui_kit::{div, prelude::*, px, rgb, Entity, MouseButton};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;

use crate::presentation::shell::ShellView;
use crate::presentation::sidebar::tool_icon;
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;

pub fn tool_card(entity: Entity<ShellView>, tool: Tool, index: usize) -> impl IntoElement {
    div()
        .id(format!("home-{}", tool.title()))
        .flex_1()
        .h(px(136.0))
        .p_4()
        .rounded_md()
        .bg(rgb(Theme::panel_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .cursor_pointer()
        .hover(|s| s.border_color(rgb(Theme::accent())).shadow_md())
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        })
        .child(
            div().flex().flex_row().items_center()
                .child(
                    div().w(px(36.0)).h(px(36.0)).rounded_lg()
                        .bg(gpui_kit::rgba(Theme::accent_tint()))
                        .flex().items_center().justify_center()
                        .child(tool_icon(tool).size(px(20.0)).text_color(rgb(Theme::accent()))),
                )
                .child(div().flex_1())
                .child(div().text_color(rgb(Theme::text_muted())).child(if crate::presentation::i18n::is_ar() { "←" } else { "→" })),
        )
        .child(div().mt_2().text_color(rgb(Theme::text())).child(crate::presentation::i18n::tool_title(tool)))
        .child(div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(crate::presentation::i18n::tool_description(tool)))
}


pub fn home(entity: Entity<ShellView>, engine: &crate::application::EngineHandle, cols: usize) -> gpui_kit::Div {
    let qpdf_big = {
        let guard = engine.lock().unwrap();
        match guard.as_ref() {
            Some(e) => {
                let v = e.version();
                format!("{}.{}.{}", v.0, v.1, v.2)
            }
            None => "—".to_string(),
        }
    };
    let stat = |big: String, label: String, icon: Icon| {
        div()
            .flex_1()
            .px_4()
            .py_4()
            .flex()
            .flex_col()
            .child(
                div().flex().flex_row().items_center().gap_2()
                    .child(icon.size(px(18.0)).text_color(rgb(Theme::accent())))
                    .child(div().text_2xl().text_color(rgb(Theme::text())).child(big)),
            )
            .child(div().mt_1().text_sm().text_color(rgb(Theme::text_muted())).child(label))
    };
    let divider = || div().w(px(1.0)).my_3().bg(rgb(Theme::border()));
    let mut root = div().flex().flex_col().gap_5().w_full().child(
        div()
            .flex()
            .flex_row()
            .rounded_lg()
            .bg(rgb(Theme::panel_bg()))
            .border_1()
            .border_color(rgb(Theme::border()))
            .shadow_sm()
            .child(stat(qpdf_big, crate::presentation::i18n::tr("QPDF version", "إصدار QPDF"), Icon::new(IconName::FileText)))
            .child(divider())
            .child(stat("13".into(), crate::presentation::i18n::tr("PDF tools", "أداة PDF"), Icon::new(IconName::LayoutGrid)))
            .child(divider())
            .child(stat("AES-256".into(), crate::presentation::i18n::tr("Encryption", "التشفير"), Icon::new(IconName::Lock))),
    );
    let groups: [(&str, &str, &[Tool]); 3] = [
        (
            "CREATE",
            "إنشاء",
            &[Tool::Merge, Tool::Split, Tool::Extract, Tool::Organize, Tool::Attachments, Tool::Overlay],
        ),
        ("PROTECT & OPTIMIZE", "حماية وتحسين", &[Tool::Encrypt, Tool::Decrypt, Tool::Optimize]),
        ("INSPECT", "فحص", &[Tool::Info, Tool::Validate, Tool::DeepInspect]),
    ];
    let mut index = 0usize;
    for (en, ar, group_tools) in groups {
        let mut section = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(Theme::text_muted()))
                    .child(crate::presentation::i18n::tr(en, ar)),
            );
        for row in group_tools.chunks(cols.max(1)) {
            let mut r = div().flex().flex_row().gap_3();
            for t in row {
                r = r.child(tool_card(entity.clone(), *t, index));
                index += 1;
            }
            section = section.child(r);
        }
        root = root.child(section);
    }
    root
}

