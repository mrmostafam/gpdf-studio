use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{div, prelude::*, px, rgb, rgba, Entity, FontWeight};

use crate::infrastructure::config;
use crate::infrastructure::platform::reveal_path;
use crate::presentation::components::ui::{icon_tile, rtl_row};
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
        .child(icon_tile(tool_icon(tool), accent, 40.0, 20.0, true))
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

    div()
        .id(format!("home-{}", tool.title()))
        .flex_1()
        .min_w_0()
        .min_h(px(138.0))
        .p_4()
        .rounded_lg()
        .bg(rgb(Theme::panel_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .when(is_ar, |d| d.items_end())
        .hover(move |s| {
            s.border_color(rgba(Theme::with_alpha(accent, 0x8c)))
                .bg(rgb(Theme::control_bg()))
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
                .text_base()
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
        let guard = engine.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some(e) => {
                let v = e.version();
                (true, format!("v{}.{}.{}", v.0, v.1, v.2), false)
            }
            None if !engine_checked => (false, "…".into(), true),
            None => (false, i18n::tr("Missing", "غير موجود"), false),
        }
    };

    // One quiet status line — the only Home stat needing action (missing
    // QPDF). Replaces the old hero-metric bar whose second stat was a
    // non-actionable tool count the sidebar already shows.
    let (status_text, status_color) = if qpdf_checking {
        (
            i18n::tr("Checking QPDF engine", "جارٍ فحص محرك QPDF"),
            Theme::text_muted(),
        )
    } else if qpdf_ok {
        (
            format!("QPDF {qpdf_big} — {}", i18n::tr("engine ready", "المحرك جاهز")),
            Theme::success(),
        )
    } else {
        (
            i18n::tr("QPDF missing — click to configure", "QPDF غير موجود — اضغط للضبط"),
            Theme::error(),
        )
    };

    let stats_entity = entity.clone();
    let stats_bar = div()
        .id("home-qpdf-status")
        .px_4()
        .py_3()
        .rounded_lg()
        .bg(rgb(Theme::panel_bg()))
        .border_1()
        .border_color(rgb(Theme::border()))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(Theme::hover_bg())))
        .on_click(move |_, _, cx| {
            stats_entity.update(cx, |v, cx| {
                v.navigate(Tool::Settings);
                cx.notify();
            });
        })
        .child(
            rtl_row()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::FileCheck)
                        .size(px(15.0))
                        .text_color(rgb(status_color)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(if qpdf_ok {
                            Theme::text()
                        } else {
                            status_color
                        }))
                        .child(status_text),
                ),
        );

    // First run = nothing picked and nothing run yet (derived from the
    // persisted recents/history, so no extra settings field): the hero
    // trades its returning-user shortcut hint for the browse/trust one.
    let saved = config::load();
    let first_run = saved.recent_files.is_empty() && saved.history.is_empty();

    // Quick-drop hero banner: guides users to drop PDFs directly onto Home (drop or click-browse opens the tool picker).
    // The page's peak: it borrows the full drop_zone signature (48px circular badge, text_base label) so Home has one loud moment.
    let hero_entity = entity.clone();
    let hero_drop = div()
        .id("home-quick-drop")
        .px_6()
        .py_6()
        .rounded_xl()
        .bg(rgba(Theme::accent_tint_soft()))
        .border_1()
        .border_dashed()
        .border_color(rgba(Theme::with_alpha(Theme::accent(), 0x66)))
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgba(Theme::accent_tint()))
                .border_color(rgba(Theme::with_alpha(Theme::accent(), 0xa6)))
        })
        .on_click(move |_, _, cx| {
            if let Some(picked) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_files() {
                hero_entity.update(cx, |v, cx| {
                    v.offer_drop(picked);
                    cx.notify();
                });
            }
        })
        .child(
            rtl_row()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .w(px(48.0))
                        .h(px(48.0))
                        .rounded_full()
                        .bg(rgba(Theme::accent_tint()))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .child(Icon::new(IconName::FileUp).size(px(24.0)).text_color(rgb(Theme::accent()))),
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
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(Theme::text()))
                                .child(i18n::tr(
                                    "Drop PDF files anywhere to get started",
                                    "أسقط ملفات PDF في أي مكان للبدء فورًا",
                                )),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(Theme::text_muted()))
                                .child(i18n::tr(
                                    if first_run {
                                        "Drop a PDF anywhere, or click to browse, then choose a tool — your original is never modified."
                                    } else {
                                        "Press Ctrl+K to jump to any tool, or pick a workspace card below."
                                    },
                                    if first_run {
                                        "أسقط ملف PDF في أي مكان أو اضغط للاستعراض ثم اختر أداة — الأصل لا يتغيّر أبدًا."
                                    } else {
                                        "اضغط Ctrl+K للانتقال السريع لأي أداة، أو اختر أداة من البطاقات أدناه."
                                    },
                                )),
                        ),
                ),
        );

    // Distilled: the QPDF card only earns its place while checking or
    // missing (the actionable states). Silent when the engine is ready —
    // a healthy tool needs no announcement on every Home visit.
    let mut root = div().flex().flex_col().gap_5().w_full();
    if !qpdf_ok {
        root = root.child(stats_bar);
    }
    root = root.child(hero_drop);

    // Recent files + recent operations, persisted in settings.json. Collected
    // and appended after the tool groups so the launchpad stays above the fold.
    let mut recent_sections: Vec<gpui_kit::Div> = Vec::new();
    if !saved.recent_files.is_empty() {
        let mut section = div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                rtl_row()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgba(Theme::with_alpha(Theme::accent(), 0xbf))))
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
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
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
        recent_sections.push(section);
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
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgba(Theme::with_alpha(Theme::info(), 0xbf))))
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
                    .rounded_md()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .hover(|s| s.bg(rgb(Theme::hover_bg())))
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
        recent_sections.push(section);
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
                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgba(Theme::with_alpha(color, 0xbf))))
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

    for section in recent_sections {
        root = root.child(section);
    }

    root
}
