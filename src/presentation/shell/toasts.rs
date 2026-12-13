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
    *slot.lock().unwrap() = Some(entity);
}

/// Queue a toast (called by views on operation completion) and notify the
/// shell immediately. Pass the caller's `cx` (App or a Context, which
/// derefs to App).
pub fn toast(cx: &mut App, message: impl Into<String>, success: bool) {
    {
        let mut q = TOASTS.lock().unwrap();
        q.push_back(Toast {
            message: message.into(),
            success,
            at: Instant::now(),
        });
        while q.len() > 3 {
            q.pop_front();
        }
    }
    if let Some(slot) = SHELL_ENTITY.get() {
        if let Some(weak) = slot.lock().unwrap().as_ref() {
            let _ = weak.update(cx, |_, cx| cx.notify());
        }
    }
}

pub(crate) fn drain_toasts() -> Vec<(String, bool)> {
    let mut q = TOASTS.lock().unwrap();
    let now = Instant::now();
    while q
        .front()
        .is_some_and(|t| now.duration_since(t.at) > Duration::from_secs(5))
    {
        q.pop_front();
    }
    q.iter().map(|t| (t.message.clone(), t.success)).collect()
}
