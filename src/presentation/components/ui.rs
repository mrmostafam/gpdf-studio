use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, prelude::*, px, rgb, rgba, App, Entity, FontWeight, MouseButton, MouseDownEvent,
    MouseUpEvent, ScrollHandle, Window,
};

use crate::infrastructure::config;
use crate::infrastructure::platform::reveal_path;
use crate::domain::page_range::PageRange;
use crate::presentation::components::file_row::suggest_output;
use crate::presentation::components::text_input::TextInput;
use crate::domain::error::{AppError, AppResult};
use crate::presentation::components::button::{button_with_icon, icon_button};
use crate::presentation::i18n;
use crate::presentation::theme::Theme;

/// Remember `path` as recently opened (best-effort; load-modify-save so
/// other settings fields are never clobbered).
pub fn record_recent(path: &Path) {
    let _ = config::update_settings(|s| config::push_recent(&mut s.recent_files, path.to_path_buf()));
}

/// Remember one finished operation for the Home history list.
pub fn record_history(tool: &str, input: Option<&Path>, output: Option<&Path>, ok: bool) {
    record_history_inner(tool, input, output, ok, false);
}

/// Like `record_history` for a success, plus open the output file when the
/// user enabled "Open output file after a successful operation".
pub fn record_history_and_open(tool: &str, input: Option<&Path>, output: Option<&Path>) {
    record_history_inner(tool, input, output, true, true);
}

fn record_history_inner(tool: &str, input: Option<&Path>, output: Option<&Path>, ok: bool, open: bool) {
    let mut should_open = false;
    let tool = tool.to_string();
    let input_buf = input.map(Path::to_path_buf);
    let output_buf = output.map(Path::to_path_buf);
    let _ = config::update_settings(|s| {
        should_open = open && ok && s.open_output_after;
        config::push_history(
            &mut s.history,
            config::HistoryEntry { tool: tool.clone(), input: input_buf.clone(), output: output_buf.clone(), ok },
        );
    });
    if should_open {
        if let Some(out) = output {
            if out.exists() {
                crate::infrastructure::platform::open_path(out);
            }
        }
    }
}

/// On picking an input file: record it as recent and, if no output was
/// chosen yet, pre-fill the suggested output next to the input.
pub fn on_picked(output: &mut Option<PathBuf>, path: &Path, suffix: &str) {
    record_recent(path);
    if output.is_none() {
        *output = Some(suggest_output(path, suffix));
    }
}

/// Reset the primary-input state (input, batch extras, suggested output) so
/// the next `add_files`/`on_picked` starts clean. Used by Change…/Clear:
/// without it a changed input silently joins the old batch and the old
/// suggested output is reused for the new file.
pub fn clear_primary(picked: &mut Option<PathBuf>, extra_files: &mut Vec<PathBuf>, output: &mut Option<PathBuf>) {
    *picked = None;
    extra_files.clear();
    *output = None;
}

/// Always (re)suggest the output for `path`, even if one was already chosen
/// for the previous input. Recent-picking stays with the caller.
pub fn replace_output(output: &mut Option<PathBuf>, path: &Path, suffix: &str) {
    *output = Some(suggest_output(path, suffix));
}

/// Pages a range field currently means for thumbnail toggling/highlighting.
/// Unlike `PageRange::parse`, a blank field means NO pages here: parse("")
/// is `1-z`, which would pre-select every thumbnail and make the first
/// click deselect instead of select.
pub fn pages_for_ui(text: &str, page_count: Option<u32>) -> Vec<u32> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    PageRange::parse(text)
        .map(|r| r.expand(page_count.unwrap_or(0)))
        .unwrap_or_default()
}

/// Height (px) of the page-preview pane in tool views (see `preview_pane`).
pub const PREVIEW_PANE_H: f32 = 400.0;

/// Track length (px) of the preview pane scrollbar: the pane height,
/// minus the 8px top/bottom insets of the thumb.
pub const PREVIEW_TRACK: f32 = PREVIEW_PANE_H - 16.0;

/// `(thumb_h, thumb_top)` for a fixed-track scroll box. `None` when content fits.
pub fn thumb_geometry(track: f32, max_off: f32, cur_off: f32) -> Option<(f32, f32)> {
    if max_off <= 0.0 || track <= 0.0 {
        return None;
    }
    let thumb_h = (track * track / (track + max_off)).clamp(28.0, track);
    Some((thumb_h, (cur_off / max_off) * (track - thumb_h)))
}

/// Scroll offset while dragging a thumb: mouse delta scaled by
/// `max_off / travel`, clamped to `0..=max_off`.
pub fn thumb_drag_offset(start_cur: f32, start_y: f32, y: f32, max_off: f32, travel: f32) -> f32 {
    if travel <= 0.0 || max_off <= 0.0 {
        return start_cur.clamp(0.0, max_off.max(0.0));
    }
    (start_cur + (y - start_y) * (max_off / travel)).clamp(0.0, max_off)
}

/// Draggable scrollbar thumb overlaid on a scroll pane along a `track` px
/// tall right (or, in RTL, left) edge. `None` when the content fits. The
/// caller supplies the mouse-down handler that records the drag start
/// (mouse y + scroll offset) on its view.
pub fn scroll_thumb(
    id: &str,
    track: f32,
    scroll: &ScrollHandle,
    on_mouse_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Option<gpui_kit::Stateful<gpui_kit::Div>> {
    let (thumb_h, thumb_top) = thumb_geometry(
        track,
        f32::from(scroll.max_offset().y),
        -f32::from(scroll.offset().y),
    )?;
    Some(
        div()
            .id(id.to_string())
            .absolute()
            .top(px(8.0 + thumb_top))
            .when(!i18n::is_ar(), |d| d.right(px(4.0)))
            .when(i18n::is_ar(), |d| d.left(px(4.0)))
            .w(px(6.0))
            .h(px(thumb_h))
            .rounded_full()
            .cursor_grab()
            .hover(|s| s.bg(rgb(Theme::accent())))
            .bg(rgba(Theme::with_alpha(Theme::text_dim(), 0x88)))
            .on_mouse_down(MouseButton::Left, on_mouse_down),
    )
}

/// Live feedback line under a page-range field: parse/validation errors in
/// red, otherwise a preview of the pages that will be selected.
pub fn page_range_hint(text: &str, page_count: Option<u32>, empty_means_all: bool) -> gpui_kit::Div {
    // The hint recomputes (including a full page expansion) on every render;
    // memoize the last (text, page_count, language) result so repeat renders
    // of an unchanged field are free.
    thread_local! {
        static HINT_CACHE: std::cell::RefCell<Option<(String, Option<u32>, bool, bool, String, u32)>> =
            const { std::cell::RefCell::new(None) };
    }
    let trimmed = text.trim();
    let ar = i18n::is_ar();
    let cached = HINT_CACHE.with(|c| {
        let g = c.borrow();
        match &*g {
            Some((t, pc, e, a, m, col)) if t == trimmed && *pc == page_count && *e == empty_means_all && *a == ar => Some((m.clone(), *col)),
            _ => None,
        }
    });
    if let Some((msg, color)) = cached {
        return div().text_xs().text_color(rgb(color)).child(msg);
    }
    let (msg, color) = if trimmed.is_empty() && !empty_means_all {
        (
            i18n::tr("Select pages below or type a range.", "اختر الصفحات بالأسفل أو اكتب نطاقًا.").to_string(),
            Theme::text_muted(),
        )
    } else if trimmed.is_empty() {
        let m = match page_count {
            Some(n) => format!(
                "{} {n} {}",
                i18n::tr("Leave empty for all pages (", "اتركه فارغًا لكل الصفحات ("),
                i18n::tr("total)", "صفحة)")
            ),
            None => i18n::tr("Leave empty for all pages.", "اتركه فارغًا لكل الصفحات."),
        };
        (m, Theme::text_muted())
    } else {
        match PageRange::parse(trimmed) {
            Err(e) => (i18n::shape_if_ar(&e.user_message()), Theme::error()),
            Ok(range) => match range.validate(page_count) {
                Err(e) => (i18n::shape_if_ar(&e.user_message()), Theme::error()),
                Ok(()) => match page_count {
                    Some(n) => {
                        let pages = range.expand(n);
                        let preview: Vec<String> = pages.iter().take(12).map(|p| p.to_string()).collect();
                        let mut s = format!("{} {}: {}", pages.len(), i18n::tr("page(s)", "صفحة"), preview.join(", "));
                        if pages.len() > 12 {
                            s.push_str(", …");
                        }
                        (i18n::shape_if_ar(&s), Theme::success())
                    }
                    None => (
                        i18n::shape_if_ar(&format!("{}: {}", i18n::tr("Range", "النطاق"), range.to_qpdf())),
                        Theme::text_muted(),
                    ),
                },
            },
        }
    };
    HINT_CACHE.with(|c| {
        *c.borrow_mut() = Some((trimmed.to_string(), page_count, empty_means_all, ar, msg.clone(), color));
    });
    div().text_xs().text_color(rgb(color)).child(msg)
}

/// Quick-fill chips for a page-range field: All / Odd / Even. Odd and Even
/// need a known page count (explicit lists, capped at 2000 pages).
pub fn page_range_chips(
    input: Entity<TextInput>,
    page_count: Option<u32>,
    id_prefix: &str,
) -> gpui_kit::Div {
    let odd_even = |start: u32| -> Option<String> {
        let n = page_count.filter(|&n| (1..=2000).contains(&n))?;
        if start > n {
            return None;
        }
        Some(
            (start..=n)
                .step_by(2)
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(","),
        )
    };
    let chip = |id: String, label: String, value: Option<String>| {
        let enabled = value.is_some();
        let mut c = div()
            .id(id)
            .px_2p5()
            .py_1()
            .rounded_full()
            .border_1()
            .border_color(rgb(if enabled {
                Theme::border_strong()
            } else {
                Theme::border()
            }))
            .bg(rgb(Theme::control_bg()))
            .text_xs()
            .text_color(rgb(if enabled {
                Theme::text()
            } else {
                Theme::text_dim()
            }))
            // DESIGN.md: a disabled chip (no page count known) has no
            // pointer affordance.
            .when(enabled, |d| d.cursor_pointer())
            .when(!enabled, |d| d.cursor_default());
        if let Some(value) = value {
            let input = input.clone();
            c = c
                .hover(|s| s.border_color(rgb(Theme::accent())))
                .on_click(move |_, window, cx| {
                    let value = value.clone();
                    input.update(cx, |v, cx| v.set_content(&value, window, cx));
                });
        }
        c.child(label)
    };
    rtl_row()
        .gap_2()
        .items_center()
        .child(chip(
            format!("{id_prefix}-chip-all"),
            i18n::tr("All pages", "كل الصفحات"),
            Some("1-z".to_string()),
        ))
        .child(chip(
            format!("{id_prefix}-chip-odd"),
            i18n::tr("Odd pages", "الصفحات الفردية"),
            odd_even(1),
        ))
        .child(chip(
            format!("{id_prefix}-chip-even"),
            i18n::tr("Even pages", "الصفحات الزوجية"),
            odd_even(2),
        ))
}

/// Outcome of processing several files with the same operation.
#[derive(Debug, Clone, Default)]
pub struct BatchOutcome {
    pub done: usize,
    pub failed: usize,
    pub first_error: Option<String>,
    pub cancelled: bool,
}

/// Run `work` for every file, writing `<stem>-<suffix>.pdf` next to each
/// input. Failures are collected (not fatal) except cancellation, which
/// stops the batch. Every file is recorded in the Home history.
pub fn run_batch<F>(tool: &str, files: &[PathBuf], suffix: &str, work: F) -> BatchOutcome
where
    F: Fn(&Path, &Path) -> AppResult<()>,
{
    let mut outcome = BatchOutcome::default();
    for input in files {
        let dest = suggest_output(input, suffix);
        match work(input, &dest) {
            Ok(()) => {
                outcome.done += 1;
                record_history(tool, Some(input), Some(&dest), true);
            }
            Err(e) => {
                outcome.failed += 1;
                if outcome.first_error.is_none() {
                    outcome.first_error = Some(i18n::shape_if_ar(&e.user_message()));
                }
                record_history(tool, Some(input), Some(&dest), false);
                if matches!(e, AppError::Cancelled) {
                    outcome.cancelled = true;
                    break;
                }
            }
        }
    }
    outcome
}

/// Rows for batch-extra files with a remove button each (`remove` edits the
/// view's own Vec). Includes the batch output hint.
pub fn extra_file_rows<T: 'static>(
    entity: Entity<T>,
    files: &[PathBuf],
    id_prefix: &str,
    remove: fn(&mut T, usize),
) -> gpui_kit::Div {
    let mut col = div().flex().flex_col().gap_2();
    for (i, p) in files.iter().enumerate() {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
        let e = entity.clone();
        col = col.child(
            div()
                .px_3()
                .py_2()
                .rounded_lg()
                .bg(rgb(Theme::panel_bg()))
                .border_1()
                .border_color(rgb(Theme::border()))
                .flex()
                .items_center()
                .gap_2()
                .child(Icon::new(IconName::FileText).size(px(15.0)).text_color(rgb(Theme::accent())))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(div().min_w_0().text_sm().text_color(rgb(Theme::text())).child(i18n::shape_if_ar(&name)))
                        .child(div().min_w_0().text_xs().text_color(rgb(Theme::text_dim())).child(i18n::shape_if_ar(&dir))),
                )
                .child(icon_button(format!("{id_prefix}-extra-{i}"), IconName::X, true, &i18n::tr("Remove", "إزالة"), move |_, _, cx| {
                    e.update(cx, |v, cx| {
                        remove(v, i);
                        cx.notify();
                    });
                })),
        );
    }
    col.child(
        div()
            .text_xs()
            .text_color(rgb(Theme::text_muted()))
            .child(i18n::tr(
                "Batch: one output file is saved next to each input.",
                "دفعة: يُحفظ ملف مخرج واحد بجانب كل ملف مدخل.",
            )),
    )
}

/// Persist a tool's last-used (non-sensitive) options for the next launch.
pub fn save_last_options(tool: &str, value: serde_json::Value) {
    let _ = config::update_settings(|s| {
        s.last_options.insert(tool.to_string(), value);
    });
}

/// Load a tool's saved options, if any.
pub fn last_options(tool: &str) -> Option<serde_json::Value> {
    config::load().last_options.get(tool).cloned()
}

/// Cache folder for a document's thumbnails (keyed by path + size + mtime).
pub fn thumb_dir_for(input: &Path) -> PathBuf {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    input.hash(&mut h);
    if let Ok(meta) = std::fs::metadata(input) {
        meta.len().hash(&mut h);
        if let Ok(t) = meta.modified() {
            t.hash(&mut h);
        }
    }
    std::env::temp_dir().join(format!("gpdf-thumbs-{:x}", h.finish()))
}

/// Delete thumbnail-cache folders in `root` last modified before `cutoff`.
/// Cache dirs are keyed per document version, so edits would otherwise
/// accumulate a 300-PNG folder per version forever.
pub fn prune_thumb_dirs(root: &Path, cutoff: std::time::SystemTime) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for entry in rd.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("gpdf-thumbs-") {
            continue;
        }
        let stale = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .is_some_and(|t| t < cutoff);
        if stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Generate page thumbnails for `input` in the background and hand them to
/// `apply` on the UI thread (empty vec on any failure). `apply` also receives
/// the originating `input` path so callers can drop stale results when the
/// user has already picked a different file.
pub fn spawn_thumbnails<T: 'static>(
    cx: &mut gpui_kit::Context<T>,
    entity: Entity<T>,
    input: PathBuf,
    count: u32,
    apply: fn(&mut T, &Path, Vec<PathBuf>),
) {
    let dir = thumb_dir_for(&input);
    let input_bg = input.clone();
    cx.spawn(async move |_, cx| {
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let thumbs = cx
            .background_executor()
            .spawn(async move {
                prune_thumb_dirs(&std::env::temp_dir(), std::time::SystemTime::now() - std::time::Duration::from_secs(7 * 24 * 3600));
                // Thumbnails are best-effort previews: encrypted inputs simply
                // produce none (the run itself takes the password field).
                crate::application::render_thumbnails(&input_bg, count, &dir, &cancel, None)
            })
            .await;
        let _ = cx.update(|cx| {
            entity.update(cx, |v, cx| {
                apply(v, &input, thumbs.unwrap_or_default());
                cx.notify();
            });
        });
    })
    .detach();
}

/// Clickable page-thumbnail grid. `selected` pages are highlighted;
/// clicking toggles a page via `toggle`.
pub fn thumbnail_grid<T: 'static>(
    entity: Entity<T>,
    thumbs: &[PathBuf],
    selected: &[u32],
    id_prefix: &str,
    toggle: fn(&mut T, &mut gpui_kit::Context<T>, u32),
) -> gpui_kit::Div {
    let mut grid = div().flex().flex_wrap().gap_3();
    for (i, path) in thumbs.iter().enumerate() {
        let page = (i + 1) as u32;
        let is_selected = selected.contains(&page);
        let e = entity.clone();
        grid = grid.child(
            div()
                .id(format!("{id_prefix}-thumb-{page}"))
                .w(px(150.0))
                .p_1p5()
                .flex()
                .flex_col()
                .gap_1()
                .items_center()
                .rounded_lg()
                .bg(rgb(Theme::panel_bg()))
                .border_1()
                .border_color(rgb(if is_selected { Theme::accent() } else { Theme::border() }))
                .cursor_pointer()
                .hover(|s| s.border_color(rgb(Theme::accent())))
                .on_click(move |_, _, cx| {
                    e.update(cx, |v, cx| {
                        toggle(v, cx, page);
                        cx.notify();
                    });
                })
                .child(
                    // Pass the PathBuf directly: a String path like
                    // "C:\..." is misread as a URI (scheme "c:") and never loads.
                    gpui_kit::img(path.clone()).w(px(140.0)).h(px(160.0)),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(if is_selected {
                            gpui_kit::FontWeight::SEMIBOLD
                        } else {
                            gpui_kit::FontWeight::NORMAL
                        })
                        .text_color(rgb(if is_selected { Theme::accent() } else { Theme::text_muted() }))
                        .child(format!("{} {page}", i18n::tr("Page", "صفحة"))),
                ),
        );
    }
    grid
}

/// Placeholder under the previews toggle while no thumbnails have arrived
/// (still rendering, or an encrypted file that yields none): says what will
/// appear and the one recovery action, instead of a silent blank.
pub fn thumbs_empty_hint() -> gpui_kit::Div {
    div()
        .text_xs()
        .text_color(rgb(Theme::text_dim()))
        .child(i18n::tr(
            "Page previews will appear here once the PDF loads. If none appear, enter the password above.",
            "ستظهر معاينات الصفحات هنا بعد تحميل PDF. وإن لم تظهر، فأدخل كلمة المرور بالأعلى.",
        ))
}

/// Page-preview pane shared by the thumbnail tool views: the fixed-height
/// scrolling thumbnail grid with its draggable scrollbar thumb overlaid.
/// `on_thumb_down` records the drag start on the owning view (the handler
/// shape `scroll_thumb` takes); element ids derive from `id_prefix`
/// (`{prefix}-thumbs-scroll`, `{prefix}-thumbs-thumb`).
pub fn preview_pane<T: 'static>(
    entity: Entity<T>,
    id_prefix: &str,
    scroll: &ScrollHandle,
    on_thumb_down: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    thumbs: &[PathBuf],
    selected: &[u32],
    toggle: fn(&mut T, &mut gpui_kit::Context<T>, u32),
) -> gpui_kit::Div {
    let thumb = scroll_thumb(&format!("{id_prefix}-thumbs-thumb"), PREVIEW_TRACK, scroll, on_thumb_down);
    div()
        .relative()
        .child(
            div()
                .id(format!("{id_prefix}-thumbs-scroll"))
                .h(px(PREVIEW_PANE_H))
                .track_scroll(scroll)
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(thumbnail_grid(entity, thumbs, selected, id_prefix, toggle)),
        )
        .when_some(thumb, |d, t| d.child(t))
}

/// Shared lifecycle state for tool views (replaces per-view Status enums).
pub enum RunState<R> {
    Idle,
    Running,
    Done(R),
    BatchDone { done: usize, failed: usize, first_error: Option<String> },
    Failed { message: String, details: Option<String> },
}

impl<R> RunState<R> {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }
}

/// Shared status panel for simple tools: idle hint, running banner (with
/// optional Cancel), success (with optional extra lines), batch summary,
/// and error with expandable details. `done_map` returns
/// (title, subtitle, reveal path, extra text lines).
#[allow(clippy::too_many_arguments)]
pub fn run_status_panel<R>(
    status: &RunState<R>,
    id_prefix: &str,
    idle: &str,
    busy: &str,
    cancel: Option<(String, Box<dyn Fn(&MouseUpEvent, &mut Window, &mut App) + 'static>)>,
    done_map: impl Fn(&R) -> (String, String, Option<PathBuf>, Vec<String>),
    show_details: bool,
    toggle: Option<Box<dyn Fn(&MouseUpEvent, &mut Window, &mut App) + 'static>>,
) -> gpui_kit::Div {
    match status {
        RunState::Idle => status_idle(idle.to_string()),
        RunState::Running => match cancel {
            Some((id, on_cancel)) => status_running_cancel(busy.to_string(), &id, move |e, w, cx| on_cancel(e, w, cx)),
            None => status_running(busy.to_string()),
        },
        RunState::Done(report) => {
            let (title, subtitle, reveal, extra) = done_map(report);
            let mut panel = status_success(id_prefix, title, Some(subtitle), reveal);
            for line in extra {
                panel = panel.child(
                    div()
                        .text_xs()
                        .text_color(rgb(Theme::text_muted()))
                        .child(line),
                );
            }
            panel
        }
        RunState::BatchDone { done, failed, first_error } => {
            if *failed == 0 {
                status_success(
                    id_prefix,
                    i18n::tr("Batch complete", "اكتملت الدفعة"),
                    Some(format!("{done} {}", i18n::tr("files done", "ملفات تمت"))),
                    None,
                )
            } else {
                status_error(
                    id_prefix,
                    first_error.clone().unwrap_or_else(|| i18n::tr("Some files failed", "فشلت بعض الملفات")),
                    Some(format!("{done} done, {failed} failed")),
                    false,
                    None,
                )
            }
        }
        RunState::Failed { message, details } => {
            status_error(id_prefix, message.clone(), details.clone(), show_details, toggle)
        }
    }
}

/// Standard single-line text field box at a `Theme::FIELD_*` width
/// (replaces the repeated `max_w(px(340.0))` wrappers in tool views).
pub fn text_field(input: Entity<TextInput>, width: f32) -> gpui_kit::Div {
    div()
        .max_w(px(width))
        .when(i18n::is_ar(), |d| d.ml_auto())
        .child(input)
}

/// Flex row that automatically mirrors to `flex_row_reverse` in Arabic RTL.
pub fn rtl_row() -> gpui_kit::Div {
    div()
        .flex()
        .when(i18n::is_ar(), |d| d.flex_row_reverse())
        .when(!i18n::is_ar(), |d| d.flex_row())
}

/// Consistent subtle field label.
pub fn field_label(text: impl AsRef<str>) -> gpui_kit::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(Theme::text_muted()))
        .child(text.as_ref().to_string())
}

/// Titled card container for grouping tool options cleanly.
pub fn section_card(title: impl AsRef<str>) -> gpui_kit::Div {
    Theme::panel()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .pb_2()
                .border_b_1()
                .border_color(rgb(Theme::border()))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(Theme::text()))
                .child(title.as_ref().to_string()),
        )
}

/// Category-tinted icon tile (Home tool cards, page header, palette rows):
/// a rounded square filled with `color` at ~8% alpha, no border, with the
/// glyph in the solid color. `large` selects the lg radius step (md otherwise).
pub fn icon_tile(
    icon: Icon,
    color: u32,
    tile: f32,
    icon_px: f32,
    large: bool,
) -> gpui_kit::Div {
    div()
        .w(px(tile))
        .h(px(tile))
        .when(large, |d| d.rounded_lg())
        .when(!large, |d| d.rounded_md())
        .bg(rgba(Theme::with_alpha(color, 0x15)))
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .child(icon.size(px(icon_px)).text_color(rgb(color)))
}

/// Circular status glyph badge for the status banners: a tinted disc with a
/// centered status icon. `bg` is an RGBA color (`Theme::with_alpha(...)`,
/// or a solid color at full alpha for the idle badge).
pub fn status_badge(
    icon: IconName,
    icon_px: f32,
    size: f32,
    bg: u32,
    color: u32,
) -> gpui_kit::Div {
    div()
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(rgba(bg))
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .child(Icon::new(icon).size(px(icon_px)).text_color(rgb(color)))
}

/// Key/value metadata row, RTL-aware.
pub fn kv_row(label: impl AsRef<str>, value: impl Into<String>) -> gpui_kit::Div {
    rtl_row()
        .gap_3()
        .py_1()
        .items_center()
        .child(
            div()
                .w(px(170.0))
                .flex_none()
                .text_sm()
                .text_color(rgb(Theme::text_muted()))
                .child(label.as_ref().to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(Theme::text()))
                .child(value.into()),
        )
}

/// Idle guidance. Distilled to nothing: the page header, drop zone /
/// picked-file card, and the labelled primary action already say what to
/// do next, so an always-on card restating that was noise on every tool
/// page. Running, success, and error banners still report state.
pub fn status_idle(_message: impl Into<String>) -> gpui_kit::Div {
    div()
}

/// Running / processing banner with accent tint.
pub fn status_running(message: impl Into<String>) -> gpui_kit::Div {
    div()
        .p_5()
        .rounded_lg()
        .bg(rgba(Theme::info_tint()))
        .border_1()
        .border_color(rgba(Theme::with_alpha(Theme::info(), 0x33)))
        .child(
            rtl_row()
                .gap_3()
                .items_center()
                .child(status_badge(
                    IconName::Loader,
                    15.0,
                    28.0,
                    Theme::with_alpha(Theme::info(), 0x2a),
                    Theme::info(),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(Theme::text()))
                        .child(message.into()),
                ),
        )
}

/// Running banner plus a Cancel button underneath (`on_cancel` fires on click).
pub fn status_running_cancel(
    message: impl Into<String>,
    id: &str,
    on_cancel: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(status_running(message))
        .child(
            rtl_row()
                .gap_2()
                .items_center()
                .child(button_with_icon(
                    id.to_string(),
                    Icon::new(IconName::X),
                    i18n::tr("Cancel", "إلغاء"),
                    false,
                    on_cancel,
                )),
        )
}

/// Success result banner with optional "Show in Folder" button when an output file/folder exists.
/// Quieter: same 28px badge / 16px glyph and medium 14px title step as the
/// running and error banners — completion is stated plainly (icon + success
/// text), not escalated above the other states.
pub fn status_success(
    id_prefix: &str,
    title: impl Into<String>,
    subtitle: Option<String>,
    reveal: Option<PathBuf>,
) -> gpui_kit::Div {
    let mut header = rtl_row()
        .gap_3()
        .items_center()
        .child(status_badge(
            IconName::CircleCheck,
            16.0,
            28.0,
            Theme::with_alpha(Theme::success(), 0x2c),
            Theme::success(),
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(Theme::success()))
                        .child(title.into()),
                )
                .when_some(subtitle, |col, sub| {
                    col.child(div().text_xs().text_color(rgb(Theme::text_muted())).child(sub))
                }),
        );

    if let Some(target) = reveal {
        header = header.child(button_with_icon(
            format!("{id_prefix}-reveal"),
            Icon::new(IconName::ExternalLink),
            i18n::tr("Show in Folder", "عرض في المجلد"),
            false,
            move |_, _, _| reveal_path(&target),
        ));
    }

    div()
        .p_5()
        .rounded_lg()
        .bg(rgba(Theme::success_tint()))
        .border_1()
        .border_color(rgba(Theme::with_alpha(Theme::success(), 0x33)))
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
}

/// Cap on diagnostics text rendered in the error banner. QPDF stderr for a
/// hostile file can be megabytes; shaping it every frame stalls the UI. The
/// full text stays in the error value — only this display copy is capped.
const MAX_DETAILS_CHARS: usize = 4_000;

fn truncate_details(details: &str) -> String {
    if details.len() <= MAX_DETAILS_CHARS {
        return details.to_string();
    }
    let mut out: String = details.chars().take(MAX_DETAILS_CHARS).collect();
    out.push_str("\n…");
    out
}

/// Char-safe cap with an ellipsis: at most `max` chars of the original text
/// plus a trailing `…`. Display copies only — callers keep the full value.
fn cap_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max).collect();
    out.push('…');
    out
}

/// Cap on one rendered diagnostic line (Inspect output, Validate messages,
/// attachment names/descriptions). Line-count caps alone do not bound a
/// hostile PDF whose single line runs to megabytes.
pub const MAX_LINE_CHARS: usize = 512;

/// Display copy of one diagnostic line, capped at `MAX_LINE_CHARS`.
pub fn display_line(line: &str) -> String {
    cap_chars(line, MAX_LINE_CHARS)
}

/// Error banner with optional expandable technical details.
pub fn status_error(
    id_prefix: &str,
    message: impl Into<String>,
    details: Option<String>,
    show_details: bool,
    on_toggle_details: Option<Box<dyn Fn(&MouseUpEvent, &mut Window, &mut App) + 'static>>,
) -> gpui_kit::Div {
    let mut box_div = div()
        .p_5()
        .rounded_lg()
        .bg(rgba(Theme::error_tint()))
        .border_1()
        .border_color(rgba(Theme::with_alpha(Theme::error(), 0x33)))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            rtl_row()
                .gap_3()
                .items_center()
                .child(status_badge(
                    IconName::CircleX,
                    16.0,
                    28.0,
                    Theme::with_alpha(Theme::error(), 0x2c),
                    Theme::error(),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(Theme::error()))
                        // Display copy capped like the details box: an
                        // `Other` payload carrying a huge buffer must not
                        // stall shaping on every frame.
                        .child(cap_chars(&message.into(), 1000)),
                ),
        );

    if let Some(d) = details {
        let d = truncate_details(&d);
        if let Some(toggle) = on_toggle_details {
            box_div = box_div
                .child(
                    div()
                        .id(format!("{id_prefix}-err-toggle"))
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(Theme::accent()))
                        .on_mouse_up(MouseButton::Left, move |e, w, cx| toggle(e, w, cx))
                        .child(if show_details {
                            i18n::tr("Hide details", "إخفاء التفاصيل")
                        } else {
                            i18n::tr("Show details", "إظهار التفاصيل")
                        }),
                )
                .when(show_details, |p| {
                    p.child(
                        div()
                            .p_3()
                            .rounded_md()
                            .bg(rgb(Theme::input_bg()))
                            .border_1()
                            .border_color(rgb(Theme::border()))
                            .text_xs()
                            .text_color(rgb(Theme::text_muted()))
                            .child(d),
                    )
                });
        } else {
            box_div = box_div.child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(Theme::input_bg()))
                    .border_1()
                    .border_color(rgb(Theme::border()))
                    .text_xs()
                    .text_color(rgb(Theme::text_muted()))
                    .child(d),
            );
        }
    }
    box_div
}

#[cfg(test)]
mod tests {
    use super::pages_for_ui;

    #[test]
    fn blank_range_selects_no_pages() {
        assert_eq!(pages_for_ui("", Some(266)), Vec::<u32>::new());
        assert_eq!(pages_for_ui("  ", Some(266)), Vec::<u32>::new());
    }

    #[test]
    fn thumb_geometry_moves_down_as_scrolled() {
        // track 384, max 384 -> thumb 192, travel 192.
        assert_eq!(super::thumb_geometry(384.0, 384.0, 0.0), Some((192.0, 0.0)));
        assert_eq!(super::thumb_geometry(384.0, 384.0, 384.0), Some((192.0, 192.0)));
        assert_eq!(super::thumb_geometry(384.0, 0.0, 0.0), None);
    }

    #[test]
    fn thumb_drag_down_scrolls_down_and_clamps() {
        assert_eq!(super::thumb_drag_offset(0.0, 100.0, 196.0, 384.0, 192.0), 192.0);
        assert_eq!(super::thumb_drag_offset(384.0, 100.0, 4.0, 384.0, 192.0), 192.0);
        assert_eq!(super::thumb_drag_offset(0.0, 100.0, 10_000.0, 384.0, 192.0), 384.0);
        assert_eq!(super::thumb_drag_offset(0.0, 100.0, -10_000.0, 384.0, 192.0), 0.0);
    }

    #[test]
    fn details_display_is_capped_without_splitting_chars() {
        use super::{truncate_details, MAX_DETAILS_CHARS};
        // Short details pass through untouched.
        assert_eq!(truncate_details("boom"), "boom");
        // Long ASCII details are capped with an ellipsis marker.
        let long = "x".repeat(MAX_DETAILS_CHARS + 500);
        let out = truncate_details(&long);
        assert!(out.ends_with("\n…"));
        assert_eq!(out.chars().count(), MAX_DETAILS_CHARS + 2);
        // Multibyte input caps by chars, never mid-char.
        let wide = "é".repeat(MAX_DETAILS_CHARS + 10);
        let out = truncate_details(&wide);
        assert_eq!(out.chars().filter(|c| *c == 'é').count(), MAX_DETAILS_CHARS);
    }

    #[test]
    fn display_line_caps_by_chars_without_splitting() {
        use super::{cap_chars, display_line, MAX_LINE_CHARS};
        assert_eq!(display_line("short"), "short");
        let long = "x".repeat(MAX_LINE_CHARS + 50);
        let out = display_line(&long);
        assert!(out.ends_with('…'));
        assert_eq!(out.chars().count(), MAX_LINE_CHARS + 1);
        // Multibyte input caps by chars, never mid-char.
        let wide = "é".repeat(MAX_LINE_CHARS + 5);
        let out = display_line(&wide);
        assert_eq!(out.chars().filter(|c| *c == 'é').count(), MAX_LINE_CHARS);
        // Exactly at the cap is untouched; one over is capped.
        assert_eq!(cap_chars(&"y".repeat(3), 3), "yyy");
        assert_eq!(cap_chars("yyyy", 3), "yyy…");
    }

    #[test]
    fn typed_range_expands() {
        assert_eq!(pages_for_ui("1,3-4", Some(10)), vec![1, 3, 4]);
        assert_eq!(pages_for_ui("1-z", Some(3)), vec![1, 2, 3]);
        assert_eq!(pages_for_ui("abc", Some(3)), Vec::<u32>::new());
        assert_eq!(pages_for_ui("1-3", None), Vec::<u32>::new());
    }

    #[test]
    fn clear_primary_drops_input_extras_and_stale_output() {
        use super::clear_primary;
        use std::path::PathBuf;
        let mut picked = Some(PathBuf::from("a.pdf"));
        let mut extra = vec![PathBuf::from("b.pdf")];
        let mut output = Some(PathBuf::from("a-out.pdf"));
        clear_primary(&mut picked, &mut extra, &mut output);
        assert_eq!(picked, None);
        assert!(extra.is_empty());
        assert_eq!(output, None, "a stale suggested output must not survive a clear/change");
    }

    #[test]
    fn replace_output_always_resuggests_for_the_new_input() {
        use super::replace_output;
        use std::path::PathBuf;
        let mut output = Some(PathBuf::from("old-folder/old-encrypted.pdf"));
        replace_output(&mut output, std::path::Path::new("new/in.pdf"), "encrypted");
        assert_eq!(output, Some(PathBuf::from("new/in-encrypted.pdf")));
    }

    #[test]
    fn prune_thumb_dirs_removes_only_stale_cache_folders() {
        use super::prune_thumb_dirs;
        use std::time::{Duration, SystemTime};
        let root = std::env::temp_dir().join(format!("gpdf-prune-test-{}", std::process::id()));
        let stale = root.join("gpdf-thumbs-old");
        let other = root.join("keep-me");
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        // Cutoff an hour ago: freshly created dirs are newer, so kept.
        prune_thumb_dirs(&root, SystemTime::now() - Duration::from_secs(3600));
        assert!(stale.is_dir());
        // Cutoff tomorrow: both cache-looking dirs are "older", pruned;
        // unrelated folders untouched.
        prune_thumb_dirs(&root, SystemTime::now() + Duration::from_secs(3600));
        assert!(!stale.exists());
        assert!(other.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }
}
