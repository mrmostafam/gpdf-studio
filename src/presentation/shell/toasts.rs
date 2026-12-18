//! Transient toast queue (bottom corner, auto-dismissed). Split out of
//! `shell.rs`. `toast()` notifies the shell view immediately — no polling.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::{App, WeakEntity};

use super::ShellView;

/// One transient toast notification.
#[derive(Clone)]
struct Toast {
    message: String,
    success: bool,
    at: Instant,
}

static TOASTS: Mutex<VecDeque<Toast>> = Mutex::new(VecDeque::new());
static SHELL_ENTITY: OnceLock<Mutex<Option<WeakEntity<ShellView>>>> = OnceLock::new();

/// Remember the shell view so `toast` can wake it right away.
pub fn set_shell_entity(entity: WeakEntity<ShellView>) {
    let slot = SHELL_ENTITY.get_or_init(|| Mutex::new(None));
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(entity);
}

/// Cap on a toast's message: a toast is a one-line summary over the result
/// banner (which keeps the full text), so a long failure message must not
/// grow a giant fixed-width overlay that re-shapes every frame.
const MAX_TOAST_CHARS: usize = 300;

fn cap_toast(message: String) -> String {
    if message.chars().count() <= MAX_TOAST_CHARS {
        return message;
    }
    let mut out: String = message.chars().take(MAX_TOAST_CHARS).collect();
    out.push('…');
    out
}

/// Queue a toast (called by views on operation completion) and notify the
/// shell immediately. Pass the caller's `cx` (App or a Context, which
/// derefs to App).
pub fn toast(cx: &mut App, message: impl Into<String>, success: bool) {
    {
        let mut q = TOASTS.lock().unwrap_or_else(|e| e.into_inner());
        q.push_back(Toast {
            message: cap_toast(message.into()),
            success,
            at: Instant::now(),
        });
        while q.len() > 3 {
            q.pop_front();
        }
    }
    if let Some(slot) = SHELL_ENTITY.get() {
        if let Some(weak) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = weak.update(cx, |_, cx| cx.notify());
        }
    }
}

pub(crate) fn drain_toasts() -> Vec<(String, bool)> {
    let mut q = TOASTS.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    while q
        .front()
        .is_some_and(|t| now.duration_since(t.at) > Duration::from_secs(5))
    {
        q.pop_front();
    }
    q.iter().map(|t| (t.message.clone(), t.success)).collect()
}

#[cfg(test)]
mod tests {
    use super::{cap_toast, MAX_TOAST_CHARS};

    #[test]
    fn toast_messages_are_capped_by_chars() {
        assert_eq!(cap_toast("done".into()), "done");
        let at_cap = "x".repeat(MAX_TOAST_CHARS);
        assert_eq!(cap_toast(at_cap.clone()), at_cap);
        let over = cap_toast("é".repeat(MAX_TOAST_CHARS + 1));
        assert!(over.ends_with('…'));
        assert_eq!(over.chars().filter(|c| *c == 'é').count(), MAX_TOAST_CHARS);
    }
}
