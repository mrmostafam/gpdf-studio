use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Entity, FontWeight};

use crate::infrastructure::config;
use crate::infrastructure::platform::reveal_path;
use crate::presentation::components::ui::rtl_row;
use crate::presentation::i18n;
use crate::presentation::shell::ShellView;
use crate::presentation::sidebar::tool_icon;
use crate::presentation::state::Tool;
use crate::presentation::theme::Theme;

pub fn tool_card(entity: Entity<ShellView>, tool: Tool) -> impl IntoElement {
    let is_ar = i18n::is_ar();
    let accent = tool.category_accent();

    let mut top = rtl_row().items_center().gap_2();
    top = top
        .child(
            div()
                .w(px(36.0))
                .h(px(36.0))
                .rounded_lg()
                .bg(rgba(Theme::with_alpha(accent, 0x26)))
                .border_1()
                .border_color(rgba(Theme::with_alpha(accent, 0x44)))
                .flex()
                .items_center()
                .justify_center()
                .child(tool_icon(tool).size(px(18.0)).text_color(rgb(accent))),
        )
        .child(div().flex_1());

    if let Some(key) = tool.shortcut() {
        top = top.child(
            div()
                .px_1p5()
                .py(px(2.0))
                .rounded_sm()
                .bg(rgb(Theme::control_bg()))
                .border_1()
                .border_color(rgb(Theme::border()))
                .text_xs()
                .text_color(rgb(Theme::text_dim()))
                .child(key),
        );
    }

    top = top.child(
        Icon::new(if is_ar {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        })
        .size(px(15.0))
        .text_color(rgb(Theme::text_dim())),
    );

    div()
        .id(format!("home-{}", tool.title()))
        .flex_1()
        .min_w_0()
        .h(px(138.0))
        .p_4()
        .rounded_lg()
        .bg(rgb(Theme::panel_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .shadow_sm()
        .cursor_pointer()
        .flex()
        .flex_col()
        .when(is_ar, |d| d.items_end())
        .hover(move |s| {
            s.border_color(rgb(accent))
                .bg(rgb(Theme::control_bg()))
                .shadow_md()
        })
        .on_click(move |_, _, cx| {
            entity.update(cx, |view, cx| {
                view.navigate(tool);
                cx.notify();
            });
        })
        .child(top.w_full())
        .child(
            div()
                .mt_3()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(Theme::text()))
                .child(i18n::tool_title(tool)),
        )
        .child(
            div()
                .mt_1()
                .text_xs()
                .text_color(rgb(Theme::text_muted()))
                .child(i18n::tool_description(tool)),
        )
}

pub fn home(
    entity: Entity<ShellView>,
    engine: &crate::application::EngineHandle,
    engine_checked: bool,
    cols: usize,
) -> gpui_kit::Div {
    let is_ar = i18n::is_ar();
    let (qpdf_ok, qpdf_big, qpdf_checking) = {
        let guard = engine.lock().unwrap();
        match guard.as_ref() {
            Some(e) => {
                let v = e.version();
                (true, format!("v{}.{}.{}", v.0, v.1, v.2), false)
            }
            None if !engine_checked => (false, "…".into(), true),
            None => (false, i18n::tr("Missing", "غير موجود"), false),
        }
    };

    let stat = |big: String, label: String, icon: IconName, color: u32, go_settings: Option<Entity<ShellView>>| {
        let mut s = div()
            .id(format!("home-stat-{label}"))
            .flex_1()
            .px_4()
            .py_3p5()
            .flex()
            .flex_col()
            .when(is_ar, |d| d.items_end());
        if let Some(nav) = go_settings {
            s = s.cursor_pointer().hover(|h| h.bg(rgb(Theme::hover_bg()))).on_click(
                move |_, _, cx| {
                    nav.update(cx, |v, cx| {
                        v.navigate(Tool::Settings);
                        cx.notify();
                    });
                },
            );
        }
        s.child(
            rtl_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded_md()
                        .bg(rgba(Theme::with_alpha(color, 0x24)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).size(px(15.0)).text_color(rgb(color))),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(if color == Theme::error() { color } else { Theme::text() }))
                        .child(big),
                ),
        )
        .child(div().mt_1().text_xs().text_color(rgb(Theme::text_muted())).child(label))
    };

    let divider = || div().w(px(1.0)).my_3().bg(rgb(Theme::border()));

    let stats_bar = div()
        .flex()
        .when(is_ar, |d| d.flex_row_reverse())
        .when(!is_ar, |d| d.flex_row())
        .rounded_lg()
        .bg(rgb(Theme::panel_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .shadow_sm()
        .child(stat(
            qpdf_big,
            if qpdf_checking {
                i18n::tr("Checking QPDF engine", "جارٍ فحص محرك QPDF")
            } else if qpdf_ok {
                i18n::tr("QPDF engine ready", "محرك QPDF جاهز")
            } else {
                i18n::tr("Click to configure QPDF", "اضغط لضبط QPDF")
            },
            IconName::FileCheck,
            if qpdf_ok {
                Theme::success()
            } else if qpdf_checking {
                Theme::text_muted()
            } else {
                Theme::error()
            },
            Some(entity.clone()),
        ))
        .child(divider())
        .child(stat(
            (Tool::ALL.len() - 2).to_string(),
            i18n::tr("Offline PDF tools", "أداة PDF محلية"),
            IconName::LayoutGrid,
            Theme::accent(),
            None,
        ))
        .child(divider())
        .child(stat(
            "AES-256".into(),
            i18n::tr("Zero-cloud privacy", "خصوصية محلية بالكامل"),
            IconName::ShieldCheck,
            Theme::info(),
            None,
        ));

    // Quick-drop hero banner: guides users to drop PDFs directly onto Home (drop opens a tool picker; click opens Merge)
    let hero_entity = entity.clone();
    let hero_drop = div()
        .id("home-quick-drop")
        .p_4()
        .rounded_xl()
        .bg(rgba(Theme::accent_tint_soft()))
        .border_1()
        .border_dashed()
        .border_color(rgba(Theme::with_alpha(Theme::accent(), 0x80)))
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgba(Theme::accent_tint()))
                .border_color(rgb(Theme::accent()))
        })
        .on_click(move |_, _, cx| {
            hero_entity.update(cx, |v, cx| {
                v.navigate(Tool::Merge);
                cx.notify();
            });
        })
        .child(
            rtl_row()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded_lg()
                        .bg(rgba(Theme::accent_tint()))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .child(Icon::new(IconName::Sparkles).size(px(19.0)).text_color(rgb(Theme::accent()))),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .when(is_ar, |d| d.items_end())
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(Theme::text()))
                                .child(i18n::tr(
                                    "Drop PDF files anywhere to get started",
                                    "أسقط ملفات PDF في أي مكان للبدء فورًا",
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(Theme::text_muted()))
                                .child(i18n::tr(
                                    "Press Ctrl+K to jump to any tool, or pick a workspace card below.",
                                    "اضغط Ctrl+K للانتقال السريع لأي أداة، أو اختر أداة من البطاقات أدناه.",
                                )),
                        ),
                ),
        );

    let mut root = div().flex().flex_col().gap_5().w_full().child(stats_bar).child(hero_drop);

    // Recent files + recent operations, persisted in settings.json.
    let saved = config::load();
    if !saved.recent_files.is_empty() {
        let mut section = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                rtl_row()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(Theme::accent())))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(Theme::text_muted()))
                            .child(i18n::tr("RECENT FILES", "ملفات حديثة")),
                    ),
            );
        for p in saved.recent_files.iter().take(5) {
            let entity2 = entity.clone();
            let path = p.clone();
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            section = section.child(
                div()
                    .id(format!("home-recent-{}", name))
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(Theme::panel_bg()))
                    .border_1()
                    .border_color(rgb(Theme::border()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|s| s.border_color(rgb(Theme::accent())))
                    .on_click(move |_, _, cx| {
                        entity2.update(cx, |v, cx| {
                            v.offer_drop(vec![path.clone()]);
                            cx.notify();
                        });
                    })
                    .child(Icon::new(IconName::FileText).size(px(15.0)).text_color(rgb(Theme::accent())))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(rgb(Theme::text()))
                            .child(i18n::shape_if_ar(&name)),
                    ),
            );
        }
        root = root.child(section);
    }
    if !saved.history.is_empty() {
        let mut section = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                rtl_row()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(Theme::info())))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(Theme::text_muted()))
                            .child(i18n::tr("RECENT OPERATIONS", "عمليات حديثة")),
                    ),
            );
        for h in saved.history.iter().take(5) {
            let label = match (&h.output, &h.input) {
                (Some(o), _) => o.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                (None, Some(i)) => i.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                (None, None) => String::new(),
            };
            let output = h.output.clone();
            let input = h.input.clone();
            let entity2 = entity.clone();
            section = section.child(
                div()
                    .id(format!("home-history-{}-{label}", h.tool))
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(Theme::panel_bg()))
                    .border_1()
                    .border_color(rgb(Theme::border()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|s| s.border_color(rgb(Theme::accent())))
                    .on_click(move |_, _, cx| {
                        if let Some(o) = &output {
                            reveal_path(o);
                        } else if let Some(i) = &input {
                            entity2.update(cx, |v, cx| {
                                v.offer_drop(vec![i.clone()]);
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        Icon::new(if h.ok { IconName::CircleCheck } else { IconName::CircleX })
                            .size(px(15.0))
                            .text_color(rgb(if h.ok { Theme::success() } else { Theme::error() })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(rgb(Theme::text()))
                            .child(i18n::shape_if_ar(&format!("{} — {label}", h.tool))),
                    ),
            );
        }
        root = root.child(section);
    }

    let groups: [(&str, &str, u32, &[Tool]); 3] = [
        (
            "EDIT & ORGANIZE",
            "تحرير وتنظيم",
            Theme::accent(),
            &[
                Tool::Merge,
                Tool::Split,
                Tool::Extract,
                Tool::Organize,
                Tool::Attachments,
                Tool::Overlay,
                Tool::Rotate,
                Tool::Render,
            ],
        ),
        (
            "PROTECT & OPTIMIZE",
            "حماية وتحسين",
            Theme::success(),
            &[Tool::Encrypt, Tool::Decrypt, Tool::Optimize],
        ),
        (
            "INSPECT",
            "فحص وتحليل",
            Theme::info(),
            &[Tool::Info, Tool::Validate, Tool::DeepInspect, Tool::Metadata],
        ),
    ];

    for (en, ar, color, group_tools) in groups {
        let mut section = div().flex().flex_col().gap_2p5().child(
            rtl_row()
                .items_center()
                .gap_2()
                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(color)))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(Theme::text_muted()))
                        .child(i18n::tr(en, ar)),
                ),
        );
        for row in group_tools.chunks(cols.max(1)) {
            let mut r = div()
                .flex()
                .when(is_ar, |d| d.flex_row_reverse())
                .when(!is_ar, |d| d.flex_row())
                .gap_3();
            for t in row {
                r = r.child(tool_card(entity.clone(), *t));
            }
            section = section.child(r);
        }
        root = root.child(section);
    }

    root
}
