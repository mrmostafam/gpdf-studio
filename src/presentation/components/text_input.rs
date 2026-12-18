use std::ops::Range;

use gpui_kit::{
    actions, div, fill, point, prelude::*, px, rgb, size, App, Bounds, ClipboardItem, Context,
    Element, ElementInputHandler, Entity, EntityInputHandler, FocusHandle, Focusable,
    GlobalElementId, LayoutId, MouseButton, MouseDownEvent, PaintQuad, Pixels, Point, Render,
    SharedString, ShapedLine, Style, TextAlign, TextRun, UTF16Selection, Window,
};

use crate::presentation::theme::Theme;

actions!(
    text_input,
    [Backspace, Delete, Left, Right, Home, End, Paste, SelectAll, Copy, Cut]
);

/// Max bytes accepted through typing/paste/IME (`set_content` prefills from
/// files are exempt). Bounds shaping cost for hostile clipboard content.
const MAX_TYPED_BYTES: usize = 100_000;

/// Snap a byte offset down to a char boundary (never past `s.len()`).
fn snap_boundary(s: &str, offset: usize) -> usize {
    let mut offset = offset.min(s.len());
    while !s.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Longest prefix of `text` fitting `room` bytes without splitting a char.
fn fit_insert<'a>(text: &'a str, room: usize) -> &'a str {
    if text.len() <= room {
        return text;
    }
    &text[..snap_boundary(text, room)]
}

/// Horizontal scroll offset (px) keeping the cursor visible in a single-line
/// field: unchanged while the cursor is visible, follows it otherwise, and
/// 0 when the whole line fits the view.
fn follow_scroll(prev: f32, view_w: f32, cursor_x: f32, line_w: f32) -> f32 {
    if view_w <= 0.0 || line_w <= view_w {
        return 0.0;
    }
    let max = line_w - view_w;
    let prev = prev.clamp(0.0, max);
    let scrolled = if cursor_x < prev {
        cursor_x
    } else if cursor_x > prev + view_w {
        cursor_x - view_w
    } else {
        prev
    };
    scrolled.clamp(0.0, max)
}

/// Minimal single-line text input (GPUI 0.3 ships no widget; based on the
/// official `input` example, trimmed).
/// shortcut: select-all is keyboard-only (no painted highlight, no drag
/// selection), char (not grapheme) boundaries, click-to-end. Masked fields
/// never copy/cut to the clipboard.
enum Placeholder {
    Text(SharedString),
    /// Resolved at render time so language switches update it live.
    Localized(&'static str, &'static str),
}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: String,
    placeholder: Placeholder,
    cursor: usize,
    /// Whole content selected via Ctrl+A (cleared by cursor movement).
    select_all: bool,
    masked: bool,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    /// Px the line is shifted left so the cursor stays in view (long inputs).
    scroll_x: f32,
}

impl TextInput {
    pub fn new_localized(cx: &mut Context<Self>, en: &'static str, ar: &'static str, masked: bool) -> Self {
        Self::new_localized_with(cx, en, ar, masked, "")
    }

    pub fn new_localized_with(
        cx: &mut Context<Self>,
        en: &'static str,
        ar: &'static str,
        masked: bool,
        initial: &str,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: initial.to_string(),
            placeholder: Placeholder::Localized(en, ar),
            cursor: initial.len(),
            select_all: false,
            masked,
            last_layout: None,
            last_bounds: None,
            scroll_x: 0.0,
        }
    }

    pub fn new_with(cx: &mut Context<Self>, placeholder: &str, masked: bool, initial: &str) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: initial.to_string(),
            placeholder: Placeholder::Text(placeholder.into()),
            cursor: initial.len(),
            select_all: false,
            masked,
            last_layout: None,
            last_bounds: None,
            scroll_x: 0.0,
        }
    }

    fn placeholder_text(&self) -> String {
        match &self.placeholder {
            Placeholder::Text(s) => s.to_string(),
            Placeholder::Localized(en, ar) => {
                crate::presentation::i18n::tr(en, ar)
            }
        }
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn handle(&self) -> &FocusHandle {
        &self.focus_handle
    }

    /// Replace the whole content programmatically (chips, prefilled fields).
    pub fn set_content(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.content = text.to_string();
        self.select_all = false;
        self.cursor = self.content.len();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    /// Like `set_content` but without a Window (async prefill completions):
    /// skips the IME notification, which only matters for live typing.
    pub fn set_content_no_window(&mut self, text: &str, cx: &mut Context<Self>) {
        self.content = text.to_string();
        self.select_all = false;
        self.cursor = self.content.len();
        cx.notify();
    }

    fn display(&self) -> (String, usize) {
        // (display text, cursor byte offset within display text)
        if self.masked && !self.content.is_empty() {
            let n = self.content.chars().count();
            let cursor_chars = self.content[..self.cursor].chars().count();
            ("•".repeat(n), cursor_chars * '•'.len_utf8())
        } else if self.content.is_empty() {
            (self.placeholder_text(), 0)
        } else if crate::presentation::i18n::is_ar() {
            (
                crate::presentation::arabic_shape::visual(&self.content),
                crate::presentation::arabic_shape::visual_cursor(&self.content, self.cursor),
            )
        } else {
            (self.content.clone(), self.cursor)
        }
    }

    fn prev_boundary(&self, offset: usize) -> usize {
        self.content[..offset].char_indices().last().map(|(i, _)| i).unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        let mut it = self.content[offset..].char_indices();
        it.next();
        it.next().map(|(i, _)| offset + i).unwrap_or(self.content.len())
    }

    fn set_cursor(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        // Mouse/IME offsets can land mid-char; slicing later would panic.
        self.cursor = snap_boundary(&self.content, offset);
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn clear_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.content.clear();
        self.select_all = false;
        self.set_cursor(0, window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.select_all {
            self.clear_all(window, cx);
        } else if self.cursor > 0 {
            let prev = self.prev_boundary(self.cursor);
            self.content.replace_range(prev..self.cursor, "");
            self.set_cursor(prev, window, cx);
            window.notify_text_input_changed(&self.focus_handle);
        }
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.select_all {
            self.clear_all(window, cx);
        } else if self.cursor < self.content.len() {
            let next = self.next_boundary(self.cursor);
            self.content.replace_range(self.cursor..next, "");
            window.notify_text_input_changed(&self.focus_handle);
            cx.notify();
        }
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = false;
        let p = self.prev_boundary(self.cursor);
        self.set_cursor(p, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = false;
        let n = self.next_boundary(self.cursor);
        self.set_cursor(n, window, cx);
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = false;
        self.set_cursor(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = false;
        let e = self.content.len();
        self.set_cursor(e, window, cx);
    }

    fn on_select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = true;
        let e = self.content.len();
        self.set_cursor(e, window, cx);
    }

    fn selected_text(&self) -> String {
        if self.select_all {
            self.content.clone()
        } else {
            String::new()
        }
    }

    fn on_copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        // Masked inputs (passwords) never reach the clipboard.
        if self.masked {
            return;
        }
        let text = self.selected_text();
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn on_cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.masked {
            return;
        }
        self.on_copy(&Copy, window, cx);
        if self.select_all {
            self.clear_all(window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
            self.replace_text_in_range(None, &text.replace(['\n', '\r'], " "), window, cx);
        }
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = false;
        window.focus(&self.focus_handle, cx);
        let mut target = self.content.len();
        if !self.content.is_empty() {
            if let (Some(bounds), Some(line)) = (self.last_bounds, self.last_layout.as_ref()) {
                if let Some(lp) = bounds.localize(&event.position) {
                    let idx = line.closest_index_for_x(lp.x + px(self.scroll_x));
                    if self.masked {
                        let chars = idx / '•'.len_utf8();
                        target = self
                            .content
                            .char_indices()
                            .nth(chars)
                            .map(|(i, _)| i)
                            .unwrap_or(self.content.len());
                    } else if !crate::presentation::i18n::is_ar() || self.content.is_ascii() {
                        target = idx.min(self.content.len());
                    }
                }
            }
        }
        self.set_cursor(target, window, cx);
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut u8o = 0;
        let mut u16c = 0;
        for ch in self.content.chars() {
            if u16c >= offset {
                break;
            }
            u16c += ch.len_utf16();
            u8o += ch.len_utf8();
        }
        u8o
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        self.content[..offset.min(self.content.len())].encode_utf16().count()
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(&mut self, range_utf16: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let start = self.offset_from_utf16(range_utf16.start);
        let end = self.offset_from_utf16(range_utf16.end);
        *actual = Some(self.offset_to_utf16(start)..self.offset_to_utf16(end));
        Some(self.content[start..end].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        if self.select_all {
            let end = self.offset_to_utf16(self.content.len());
            return Some(UTF16Selection { range: 0..end, reversed: false });
        }
        let c = self.offset_to_utf16(self.cursor);
        Some(UTF16Selection { range: c..c, reversed: false })
    }

    fn set_selected_text_range(&mut self, range_utf16: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.select_all = range_utf16.start == 0
            && range_utf16.end >= self.offset_to_utf16(self.content.len())
            && !self.content.is_empty();
        let c = self.offset_from_utf16(range_utf16.end);
        self.set_cursor(c, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, new_text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.select_all {
            self.content.clear();
            self.cursor = 0;
            self.select_all = false;
        }
        let room = MAX_TYPED_BYTES.saturating_sub(self.content.len());
        let text = fit_insert(new_text, room);
        self.content.replace_range(self.cursor..self.cursor, text);
        self.cursor += text.len();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, _: Option<Range<usize>>, new_text: &str, _: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, new_text, window, cx);
    }

    fn bounds_for_range(&mut self, range_utf16: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let (_, dcur) = self.display();
        let _ = dcur;
        let line = self.last_layout.as_ref()?;
        let start = self.offset_from_utf16(range_utf16.start);
        let end = self.offset_from_utf16(range_utf16.end);
        Some(Bounds::from_corners(
            point(bounds.left() + line.x_for_index(start) - px(self.scroll_x), bounds.top()),
            point(bounds.left() + line.x_for_index(end) - px(self.scroll_x), bounds.bottom()),
        ))
    }

    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let lp = self.last_bounds?.localize(&point)?;
        let line = self.last_layout.as_ref()?;
        Some(self.offset_to_utf16(line.closest_index_for_x(lp.x + px(self.scroll_x))))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    scroll: f32,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = gpui_kit::relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> PrepaintState {
        let input = self.input.read(cx);
        let (display, dcur) = input.display();
        let empty = input.content.is_empty();
        let style = window.text_style();
        let run = TextRun {
            len: display.len(),
            font: style.font(),
            color: if empty { rgb(Theme::text_muted()).into() } else { rgb(Theme::text()).into() },
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(display.into(), font_size, &[run], None);
        let scroll = follow_scroll(
            input.scroll_x,
            f32::from(bounds.size.width),
            f32::from(line.x_for_index(dcur)),
            f32::from(line.width()),
        );
        let cursor = input.focus_handle.is_focused(window).then(|| {
            fill(
                Bounds::new(
                    point(bounds.left() + line.x_for_index(dcur) - px(scroll), bounds.top()),
                    size(px(2.), bounds.bottom() - bounds.top()),
                ),
                rgb(Theme::accent()),
            )
        });
        PrepaintState { line: Some(line), cursor, scroll }
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), state: &mut PrepaintState, window: &mut Window, cx: &mut App) {
        let fh = self.input.read(cx).focus_handle.clone();
        window.handle_input(&fh, ElementInputHandler::new(bounds, self.input.clone()), cx);
        let line = state.line.take().unwrap();
        let scroll = state.scroll;
        let _ = line.paint(
            point(bounds.origin.x - px(scroll), bounds.origin.y),
            window.line_height(),
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if let Some(cursor) = state.cursor.take() {
            window.paint_quad(cursor);
        }
        self.input.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
            input.scroll_x = scroll;
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        div()
            .key_context("TextInput")
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_copy))
            .on_action(cx.listener(Self::on_cut))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .cursor(gpui_kit::CursorStyle::IBeam)
            .bg(rgb(Theme::input_bg()))
            .border_1()
            .when(focused, |d| d.shadow_sm())
            .border_color(rgb(if focused { Theme::accent() } else { Theme::border_strong() }))
            .rounded_md()
            .px_3()
            .py(px(9.0))
            .text_sm()
            .child(TextElement { input: cx.entity() })
    }
}

#[cfg(test)]
mod tests {
    use super::{fit_insert, follow_scroll, snap_boundary};

    #[test]
    fn snap_boundary_never_splits_a_char() {
        // "aé" — é is 2 bytes (offsets 1..3).
        let s = "aé";
        assert_eq!(snap_boundary(s, 0), 0);
        assert_eq!(snap_boundary(s, 1), 1);
        assert_eq!(snap_boundary(s, 2), 1, "mid-char snaps down");
        assert_eq!(snap_boundary(s, 3), 3);
        assert_eq!(snap_boundary(s, 99), 3, "clamped to len");
        assert_eq!(snap_boundary("", 5), 0);
    }

    #[test]
    fn fit_insert_respects_byte_room_at_boundaries() {
        assert_eq!(fit_insert("hello", 10), "hello");
        assert_eq!(fit_insert("hello", 5), "hello");
        assert_eq!(fit_insert("hello", 3), "hel");
        // Room landing inside é (bytes 1..3 of "aé…") drops to the boundary.
        assert_eq!(fit_insert("aébc", 2), "a");
        assert_eq!(fit_insert("aébc", 0), "");
    }

    #[test]
    fn follow_scroll_keeps_cursor_visible() {
        // Line fits the view: never scrolls.
        assert_eq!(follow_scroll(50.0, 200.0, 10.0, 180.0), 0.0);
        assert_eq!(follow_scroll(50.0, 200.0, 190.0, 200.0), 0.0);
        // Cursor comfortably inside the window: unchanged.
        assert_eq!(follow_scroll(100.0, 200.0, 150.0, 1000.0), 100.0);
        assert_eq!(follow_scroll(100.0, 200.0, 300.0, 1000.0), 100.0);
        // Cursor past the right edge / before the left edge: follows.
        assert_eq!(follow_scroll(100.0, 200.0, 450.0, 1000.0), 250.0);
        assert_eq!(follow_scroll(100.0, 200.0, 40.0, 1000.0), 40.0);
        // Home key: back to the start.
        assert_eq!(follow_scroll(100.0, 200.0, 0.0, 1000.0), 0.0);
        // End of line: clamped to max scroll, never past the line end.
        assert_eq!(follow_scroll(0.0, 200.0, 1000.0, 1000.0), 800.0);
        // Stale prev beyond the (shrunk) line is clamped first.
        assert_eq!(follow_scroll(900.0, 200.0, 850.0, 1000.0), 800.0);
    }
}
