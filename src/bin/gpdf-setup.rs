//! GPDF Studio modern installer (per-user, no UAC) with QPDF embedded.
//!
//! The payload in `installer/payload/` is staged by
//! `scripts/build-installer.ps1` and embedded via `include_bytes!`.
//! Keep the file list in sync with `build.rs` (`SETUP_PAYLOAD`).
//!
//! GUI: single-window setup like the app itself (Mica + dark + violet).
//! Headless: `--install --quiet [--dir <path>] [--no-desktop]
//! [--no-start-menu] [--no-pdf-assoc]` / `--uninstall --quiet`.

#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{
    div, img, prelude::*, px, relative, rgb, rgba, size, App, Bounds, Context, Entity,
    FontWeight, MouseButton, MouseUpEvent, Render, Window, WindowBackgroundAppearance,
    WindowBounds, WindowControlArea, WindowOptions,
};

// Dark theme values copied from `src/presentation/theme.rs` (brand violet).
// shortcut: installer is dark-only, upgrade if the app gains light installer skins.
const BG: u32 = 0x0b0c10;
const SIDEBAR_BG: u32 = 0x12141c;
const PANEL_BG: u32 = 0x191b26;
const CONTROL_BG: u32 = 0x222534;
const INPUT_BG: u32 = 0x101219;
const HOVER_BG: u32 = 0x2b2f42;
const BORDER: u32 = 0x2a2d3e;
const BORDER_STRONG: u32 = 0x3a3f56;
const ACCENT: u32 = 0x7c5cff;
const ACCENT_HOVER: u32 = 0x8d6fff;
const TEXT: u32 = 0xf3f4f9;
const TEXT_MUTED: u32 = 0x9ca1b6;
const SUCCESS: u32 = 0x30c46c;
const ERROR: u32 = 0xf05258;
const INFO: u32 = 0x38bdf8;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REG_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\GPDFStudio";
const PROGID_KEY: &str = r"HKCU\Software\Classes\GPDFStudio.PDF";
const PDF_EXT_KEY: &str = r"HKCU\Software\Classes\.pdf";
const APP_NAME: &str = "GPDF Studio";

/// Embedded payload: (file name, bytes). Staged by `scripts/build-installer.ps1`.
const PAYLOAD: &[(&str, &[u8])] = &[
    ("gpdf-studio.exe", include_bytes!("../../installer/payload/gpdf-studio.exe")),
    ("qpdf.exe", include_bytes!("../../installer/payload/qpdf.exe")),
    ("qpdf30.dll", include_bytes!("../../installer/payload/qpdf30.dll")),
    ("pdfium.dll", include_bytes!("../../installer/payload/pdfium.dll")),
    ("concrt140.dll", include_bytes!("../../installer/payload/concrt140.dll")),
    ("msvcp140.dll", include_bytes!("../../installer/payload/msvcp140.dll")),
    ("msvcp140_1.dll", include_bytes!("../../installer/payload/msvcp140_1.dll")),
    ("msvcp140_2.dll", include_bytes!("../../installer/payload/msvcp140_2.dll")),
    (
        "msvcp140_atomic_wait.dll",
        include_bytes!("../../installer/payload/msvcp140_atomic_wait.dll"),
    ),
    (
        "msvcp140_codecvt_ids.dll",
        include_bytes!("../../installer/payload/msvcp140_codecvt_ids.dll"),
    ),
    ("vcruntime140.dll", include_bytes!("../../installer/payload/vcruntime140.dll")),
    ("vcruntime140_1.dll", include_bytes!("../../installer/payload/vcruntime140_1.dll")),
    (
        "QPDF-LICENSE.txt",
        include_bytes!("../../installer/payload/QPDF-LICENSE.txt"),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Install,
    Uninstall,
}

fn detect_mode(args: &[String], exe_name: &str) -> Mode {
    let flag = args
        .iter()
        .any(|a| a.eq_ignore_ascii_case("--uninstall") || a.eq_ignore_ascii_case("/uninstall"));
    if flag || exe_name.to_lowercase().contains("uninstall") {
        Mode::Uninstall
    } else {
        Mode::Install
    }
}

fn is_quiet(args: &[String]) -> bool {
    const FLAGS: &[&str] = &["--quiet", "/quiet", "--silent", "/silent", "/S"];
    args.iter().any(|a| FLAGS.iter().any(|f| a.eq_ignore_ascii_case(f)))
}

fn dir_arg(args: &[String]) -> Option<PathBuf> {
    args.windows(2)
        .find(|w| w[0].eq_ignore_ascii_case("--dir"))
        .map(|w| PathBuf::from(&w[1]))
}

/// `(desktop, start_menu, pdf_assoc)` for a headless install: all on by
/// default, each opt-out via `--no-desktop` / `--no-start-menu` /
/// `--no-pdf-assoc` (slash form accepted too).
fn headless_options(args: &[String]) -> (bool, bool, bool) {
    let has = |flag: &str| {
        args.iter()
            .any(|a| a.eq_ignore_ascii_case(flag) || a.eq_ignore_ascii_case(&format!("/{}", flag.trim_start_matches('-'))))
    };
    (!has("--no-desktop"), !has("--no-start-menu"), !has("--no-pdf-assoc"))
}

static UNINSTALL_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Unique temp script path per uninstall (pid + counter): a predictable
/// name could be replaced between our write and PowerShell reading it.
fn uninstall_script_path() -> PathBuf {
    let n = UNINSTALL_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("gpdf-studio-uninstall-{}-{n}.ps1", std::process::id()))
}

fn default_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        .join("Programs")
        .join(APP_NAME)
}

fn exe_parent() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn desktop_link() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join(format!("{APP_NAME}.lnk")))
}

fn start_menu_link() -> Option<PathBuf> {
    dirs::data_dir().map(|d| {
        d.join(r"Microsoft\Windows\Start Menu\Programs")
            .join(format!("{APP_NAME}.lnk"))
    })
}

/// Quote a string as a PowerShell single-quoted literal.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn create_shortcut(link: &Path, target: &Path, working_dir: &Path) {
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});\
         $s.TargetPath={};$s.WorkingDirectory={};$s.IconLocation={};$s.Save()",
        ps_quote(&link.to_string_lossy()),
        ps_quote(&target.to_string_lossy()),
        ps_quote(&working_dir.to_string_lossy()),
        ps_quote(&format!("{},0", target.to_string_lossy())),
    );
    let mut ps = Command::new("powershell");
    ps.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &script]);
    // CREATE_NO_WINDOW: no console flash while creating the shortcut.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        ps.creation_flags(0x0800_0000);
    }
    let _ = ps.output();
}

fn remove_quiet(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// A command with all stdio detached, so `reg.exe`/PowerShell output
/// (e.g. "ERROR: ... unable to find the specified registry key") never
/// leaks into the launching terminal or flashes a console window.
fn quiet_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // CREATE_NO_WINDOW: detached stdio alone still flashes a console window
    // for console children of this GUI process.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn reg_add_sz(name: &str, value: &str) {
    reg_add_sz_at(REG_KEY, name, value);
}

fn reg_add_sz_at(key: &str, name: &str, value: &str) {
    let _ = quiet_command("reg")
        .args(["add", key, "/f", "/v", name, "/t", "REG_SZ", "/d", value])
        .status();
}

fn reg_add_default_at(key: &str, value: &str) {
    let _ = quiet_command("reg")
        .args(["add", key, "/f", "/ve", "/t", "REG_SZ", "/d", value])
        .status();
}

fn reg_delete_key_at(key: &str) {
    let _ = quiet_command("reg").args(["delete", key, "/f"]).status();
}

/// Register GPDF Studio in Explorer's "Open with" menu for PDFs (per-user
/// HKCU only; never hijacks the default .pdf association).
fn register_pdf_assoc(dir: &Path) {
    let app_exe = dir.join("gpdf-studio.exe");
    reg_add_default_at(PROGID_KEY, "GPDF Studio PDF");
    reg_add_default_at(
        &format!(r"{PROGID_KEY}\shell\open\command"),
        &format!("\"{}\" \"%1\"", app_exe.display()),
    );
    reg_add_default_at(
        &format!(r"{PROGID_KEY}\DefaultIcon"),
        &format!("\"{}\",0", app_exe.display()),
    );
    reg_add_sz_at(&format!(r"{PDF_EXT_KEY}\OpenWithProgids"), "GPDFStudio.PDF", "");
}

fn unregister_pdf_assoc() {
    reg_delete_key_at(PROGID_KEY);
    let _ = quiet_command("reg")
        .args(["delete", &format!(r"{PDF_EXT_KEY}\OpenWithProgids"), "/f", "/v", "GPDFStudio.PDF"])
        .status();
}

fn reg_add_dword(name: &str) {
    let _ = quiet_command("reg")
        .args(["add", REG_KEY, "/f", "/v", name, "/t", "REG_DWORD", "/d", "1"])
        .status();
}

fn reg_delete_key() {
    let _ = quiet_command("reg").args(["delete", REG_KEY, "/f"]).status();
}

fn already_installed() -> bool {
    quiet_command("reg")
        .args(["query", REG_KEY])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn register_uninstall(dir: &Path) {
    let uninstaller = dir.join("uninstall.exe");
    let app_exe = dir.join("gpdf-studio.exe");
    reg_add_sz("DisplayName", APP_NAME);
    reg_add_sz("DisplayVersion", VERSION);
    reg_add_sz("Publisher", APP_NAME);
    reg_add_sz("InstallLocation", &dir.to_string_lossy());
    reg_add_sz("UninstallString", &format!("\"{}\"", uninstaller.to_string_lossy()));
    reg_add_sz("DisplayIcon", &format!("\"{}\"", app_exe.to_string_lossy()));
    reg_add_dword("NoModify");
    reg_add_dword("NoRepair");
}

/// Write the embedded payload into `dir`, add shortcuts + registry entry.
/// Returns the path of the installed app executable.
fn install_to(
    dir: &Path,
    desktop: bool,
    start_menu: bool,
    pdf_assoc: bool,
    progress: &dyn Fn(f32, &str),
) -> Result<PathBuf, String> {
    // A dev build without staged payload embeds empty placeholders.
    let app_bytes = PAYLOAD[0].1.len();
    if app_bytes < 1_000_000 {
        return Err(
            "Bundled application files are missing. Build the installer with \
             scripts\\build-installer.ps1 so the payload is embedded."
                .to_string(),
        );
    }
    // Every payload file must be a real staged file, not an empty
    // placeholder from a plain `cargo build` (these fail late and cryptically
    // at runtime, e.g. an empty qpdf.exe breaks version detection).
    for (name, bytes) in PAYLOAD.iter() {
        if bytes.is_empty() {
            return Err(format!(
                "Bundled payload file is missing or empty: {name}. \
                 Rebuild the installer with scripts\\build-installer.ps1."
            ));
        }
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Cannot create folder {}: {e}", dir.display()))?;

    // Write each file to a temp sibling then rename over the target, so a
    // failed/interrupted install never leaves a truncated file in place.
    let total = PAYLOAD.len() as f32;
    for (i, (name, bytes)) in PAYLOAD.iter().enumerate() {
        progress(i as f32 / total, name);
        let tmp = dir.join(format!("{name}.tmp"));
        let dest = dir.join(name);
        let write_err = std::fs::write(&tmp, bytes)
            .and_then(|()| std::fs::rename(&tmp, &dest))
            .map_err(|e| {
                if *name == "gpdf-studio.exe" {
                    format!("Cannot write {name}: {e}. Close GPDF Studio and try again.")
                } else {
                    format!("Cannot write {name}: {e}")
                }
            });
        if let Err(e) = write_err {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }

    progress(0.9, "uninstall.exe");
    let uninstaller = dir.join("uninstall.exe");
    let self_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if self_exe != uninstaller {
        std::fs::copy(&self_exe, &uninstaller)
            .map_err(|e| format!("Cannot write uninstall.exe: {e}"))?;
    }

    progress(0.95, "Shortcuts");
    let app_exe = dir.join("gpdf-studio.exe");
    if desktop {
        if let Some(link) = desktop_link() {
            create_shortcut(&link, &app_exe, dir);
        }
    }
    if start_menu {
        if let Some(link) = start_menu_link() {
            if let Some(parent) = link.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            create_shortcut(&link, &app_exe, dir);
        }
    }

    register_uninstall(dir);
    if pdf_assoc {
        register_pdf_assoc(dir);
    }
    progress(1.0, "Done");
    Ok(app_exe)
}

/// Remove shortcuts + registry entry now, and spawn a detached delayed
/// cleanup that deletes the known payload files (the running
/// `uninstall.exe` itself can only go after this process exits).
fn uninstall_from(dir: &Path) -> Result<(), String> {
    if let Some(link) = desktop_link() {
        remove_quiet(&link);
    }
    if let Some(link) = start_menu_link() {
        remove_quiet(&link);
    }
    reg_delete_key();
    unregister_pdf_assoc();

    // Detached PowerShell cleanup: quoting through `cmd /c` would mangle
    // paths with spaces, so write a temp script instead. It sleeps first
    // so this process can exit and unlock `uninstall.exe`, then removes
    // only the known payload files (the folder goes only if now empty).
    let script_path = uninstall_script_path();
    // Close the app first, or its locked exe silently survives the
    // "successful" uninstall (shortcuts/registry already gone).
    let mut script = String::from(
        "Start-Sleep -Seconds 2\nGet-Process gpdf-studio -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue\nStart-Sleep -Milliseconds 500\n",
    );
    let mut names: Vec<String> = PAYLOAD.iter().map(|(n, _)| n.to_string()).collect();
    names.push("uninstall.exe".to_string());
    for name in &names {
        let file = dir.join(name);
        script.push_str(&format!(
            "Remove-Item -Force {} -ErrorAction SilentlyContinue\n",
            ps_quote(&file.to_string_lossy())
        ));
    }
    script.push_str(&format!(
        "Remove-Item -Force {} -ErrorAction SilentlyContinue\n",
        ps_quote(&dir.to_string_lossy())
    ));
    script.push_str(&format!(
        "Remove-Item -Force {} -ErrorAction SilentlyContinue\n",
        ps_quote(&script_path.to_string_lossy())
    ));
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Cannot write cleanup script: {e}"))?;
    quiet_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .spawn()
        .map_err(|e| format!("Cannot start cleanup: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// GUI
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Shared {
    progress: f32,
    status: String,
    done: bool,
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Install,
    Installing,
    Done,
    Failed,
    UninstallConfirm,
}

struct SetupView {
    mode: Mode,
    screen: Screen,
    dir: PathBuf,
    desktop: bool,
    start_menu: bool,
    pdf_assoc: bool,
    already: bool,
    progress: f32,
    status: String,
    error: Option<String>,
    shared: Option<Arc<Mutex<Shared>>>,
}

fn with_alpha(color: u32, alpha: u8) -> u32 {
    (color << 8) | alpha as u32
}

#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Primary,
    Secondary,
    Danger,
}

fn btn(
    id: impl Into<String>,
    label: impl Into<String>,
    variant: Btn,
    big: bool,
    on_click: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (bg, border, fg) = match variant {
        Btn::Primary => (ACCENT, ACCENT, 0xffffff),
        Btn::Danger => (ERROR, ERROR, 0xffffff),
        Btn::Secondary => (CONTROL_BG, BORDER_STRONG, TEXT),
    };
    div()
        .id(id.into())
        .when(big, |d| d.px_8().py_3().text_base())
        .when(!big, |d| d.px_4().py_2().text_sm())
        .rounded_md()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::MEDIUM)
        .shadow_sm()
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .text_color(rgb(fg))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(rgb(match variant {
                Btn::Primary => ACCENT_HOVER,
                Btn::Danger => 0xf87171,
                Btn::Secondary => HOVER_BG,
            }))
        })
        .on_mouse_up(MouseButton::Left, on_click)
        .child(label.into())
}

fn toggle_row(
    entity: Entity<SetupView>,
    id: &str,
    label: &str,
    checked: bool,
    apply: impl Fn(&mut SetupView, bool) + 'static,
) -> impl IntoElement {
    div()
        .id(id.to_string())
        .w_full()
        .py_1()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .cursor_pointer()
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            entity.update(cx, |v, cx| {
                apply(v, !checked);
                cx.notify();
            });
        })
        .child(div().text_sm().text_color(rgb(TEXT)).child(label.to_string()))
        .child(
            div()
                .w(px(40.0))
                .h(px(22.0))
                .px(px(3.0))
                .rounded_full()
                .bg(rgb(if checked { ACCENT } else { CONTROL_BG }))
                .border_1()
                .border_color(rgb(if checked { ACCENT } else { BORDER_STRONG }))
                .flex()
                .flex_row()
                .items_center()
                .when(checked, |d| d.justify_end())
                .when(!checked, |d| d.justify_start())
                .child(
                    div()
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded_full()
                        .bg(rgb(0xffffff)),
                ),
        )
}

fn panel() -> gpui_kit::Div {
    div()
        .p_4()
        .rounded_lg()
        .bg(rgb(PANEL_BG))
        .border_1()
        .border_color(rgb(BORDER))
        .shadow_sm()
}

fn payload_mb() -> usize {
    PAYLOAD.iter().map(|(_, b)| b.len()).sum::<usize>() / 1_000_000
}

impl SetupView {
    fn new(cx: &mut Context<Self>, mode: Mode) -> Self {
        let dir = match mode {
            Mode::Install => default_dir(),
            Mode::Uninstall => exe_parent(),
        };
        let screen = match mode {
            Mode::Install => Screen::Install,
            Mode::Uninstall => Screen::UninstallConfirm,
        };

        // Poll the install thread's shared progress (same pattern as the
        // toast polling in the app's shell).
        let weak = cx.weak_entity();
        cx.spawn(async move |_, cx| loop {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(120))
                .await;
            let _ = cx.update(|cx| {
                let _ = weak.update(cx, |v, cx| {
                    if let Some(shared) = v.shared.clone() {
                        let (progress, status, done, error) = {
                            let s = shared.lock().unwrap_or_else(|e| e.into_inner());
                            (s.progress, s.status.clone(), s.done, s.error.clone())
                        };
                        v.progress = progress;
                        v.status = status;
                        if done {
                            v.screen = if error.is_some() {
                                Screen::Failed
                            } else {
                                Screen::Done
                            };
                            v.error = error;
                            v.shared = None;
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();

        Self {
            mode,
            screen,
            dir,
            desktop: true,
            start_menu: true,
            pdf_assoc: true,
            already: matches!(mode, Mode::Install) && already_installed(),
            progress: 0.0,
            status: String::new(),
            error: None,
            shared: None,
        }
    }

    fn start_install(&mut self, cx: &mut Context<Self>) {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let for_thread = shared.clone();
        let for_progress = shared.clone();
        let dir = self.dir.clone();
        let (desktop, start_menu, pdf_assoc) = (self.desktop, self.start_menu, self.pdf_assoc);
        std::thread::spawn(move || {
            let result = install_to(&dir, desktop, start_menu, pdf_assoc, &move |p, name| {
                let mut s = for_progress.lock().unwrap_or_else(|e| e.into_inner());
                s.progress = p;
                s.status = name.to_string();
            });
            let mut s = for_thread.lock().unwrap_or_else(|e| e.into_inner());
            s.done = true;
            if s.progress < 1.0 {
                s.progress = 1.0;
            }
            if let Err(e) = result {
                s.error = Some(e);
            }
        });
        self.shared = Some(shared);
        self.screen = Screen::Installing;
        self.progress = 0.0;
        self.status = "Starting…".to_string();
        self.error = None;
        cx.notify();
    }

    fn launch_app(&self) {
        let exe = self.dir.join("gpdf-studio.exe");
        let _ = quiet_command(&exe.to_string_lossy())
            .current_dir(&self.dir)
            .spawn();
    }

    fn titlebar(&self) -> impl IntoElement {
        div()
            .h(px(42.0))
            .flex()
            .flex_row()
            .items_center()
            .pl_3()
            .gap_2()
            .bg(rgb(SIDEBAR_BG))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(img(format!("logo-{ACCENT:06x}.svg")).w(px(24.0)).h(px(24.0)).flex_none())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(APP_NAME),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(match self.mode {
                                Mode::Install => format!("Setup v{VERSION}"),
                                Mode::Uninstall => "Uninstall".to_string(),
                            }),
                    ),
            )
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("setup-min")
                    .h_full()
                    .px_3p5()
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .window_control_area(WindowControlArea::Min)
                    .text_color(rgb(TEXT_MUTED))
                    .hover(|s| s.bg(rgb(HOVER_BG)).text_color(rgb(TEXT)))
                    .on_mouse_up(MouseButton::Left, |_, window, _| window.minimize_window())
                    .child(Icon::new(IconName::Minus).size(px(15.0))),
            )
            .child(
                div()
                    .id("setup-close")
                    .h_full()
                    .px_3p5()
                    .cursor_pointer()
                    .flex()
                    .flex_row()
                    .items_center()
                    .window_control_area(WindowControlArea::Close)
                    .text_color(rgb(TEXT_MUTED))
                    .hover(|s| s.bg(rgb(ERROR)).text_color(rgb(0xffffff)))
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.quit())
                    .child(Icon::new(IconName::X).size(px(15.0))),
            )
    }

    fn install_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let browse_entity = cx.entity();
        let desktop_entity = cx.entity();
        let start_entity = cx.entity();
let pdf_entity = cx.entity();
        let install_entity = cx.entity();
        let cancel_entity = cx.entity();

        div()
            .flex_1()
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(format!("Install {APP_NAME}")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_MUTED))
                            .child("Every PDF tool in one place — and the QPDF engine is built in."),
                    ),
            )
            .child(
                panel().child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded_full()
                                .bg(rgba(with_alpha(ACCENT, 0x2e)))
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_center()
                                .flex_none()
                                .child(
                                    Icon::new(IconName::ShieldCheck)
                                        .size(px(18.0))
                                        .text_color(rgb(ACCENT)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT))
                                        .child("QPDF engine bundled"),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(rgb(TEXT_MUTED))
                                        .child(format!(
                                            "No separate QPDF installation needed · {} MB embedded payload",
                                            payload_mb()
                                        )),
                                ),
                        ),
                ),
            )
            .when(self.already, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(IconName::Info)
                                .size(px(14.0))
                                .text_color(rgb(TEXT_MUTED)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child("GPDF Studio is already installed — continuing will update it."),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_MUTED))
                            .child("Installation folder"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .rounded_md()
                                    .bg(rgb(INPUT_BG))
                                    .border_1()
                                    .border_color(rgb(BORDER_STRONG))
                                    .px_3()
                                    .py(px(9.0))
                                    .text_sm()
                                    .text_color(rgb(TEXT))
                                    .child(self.dir.to_string_lossy().to_string()),
                            )
                            .child(btn(
                                "setup-browse",
                                "Browse…",
                                Btn::Secondary,
                                false,
                                move |_, _, cx| {
                                    if let Some(picked) = rfd::FileDialog::new().pick_folder() {
                                        browse_entity.update(cx, |v, cx| {
                                            v.dir = picked.join(APP_NAME);
                                            cx.notify();
                                        });
                                    }
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(toggle_row(
                        desktop_entity,
                        "setup-desktop",
                        "Desktop shortcut",
                        self.desktop,
                        |v, on| v.desktop = on,
                    ))
                    .child(toggle_row(
                        start_entity,
                        "setup-startmenu",
                        "Start menu shortcut",
                        self.start_menu,
                        |v, on| v.start_menu = on,
                    ))
                    .child(toggle_row(
                        pdf_entity,
                        "setup-pdfassoc",
                        "Show in Explorer \"Open with\" for PDF files",
                        self.pdf_assoc,
                        |v, on| v.pdf_assoc = on,
                    )),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("GPDF Studio v{VERSION} · includes QPDF (Apache License 2.0)")),
                    )
                    .child(div().flex().flex_row().gap_2()
                        .child(btn(
                            "setup-cancel",
                            "Cancel",
                            Btn::Secondary,
                            true,
                            move |_, _, cx| {
                                cancel_entity.update(cx, |_, cx| cx.quit());
                            },
                        ))
                        .child(btn(
                            "setup-install",
                            "Install",
                            Btn::Primary,
                            true,
                            move |_, _, cx| {
                                install_entity.update(cx, |v, cx| v.start_install(cx));
                            },
                        ))),
            )
    }

    fn installing_screen(&self) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child(format!("Installing {APP_NAME}…")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Loader)
                            .size(px(15.0))
                            .text_color(rgb(INFO)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("Copying {}…", self.status)),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(10.0))
                    .rounded_full()
                    .bg(rgb(CONTROL_BG))
                    .child(
                        div()
                            .h_full()
                            .w(relative(self.progress.clamp(0.0, 1.0)))
                            .rounded_full()
                            .bg(rgb(ACCENT)),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child(format!("{}%", (self.progress * 100.0) as u32)),
            )
            .child(div().flex_1())
    }

    fn done_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let launch_entity = cx.entity();
        let finish_entity = cx.entity();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p_6()
            .gap_4()
            .child(
                div()
                    .w(px(64.0))
                    .h(px(64.0))
                    .rounded_full()
                    .bg(rgba(with_alpha(SUCCESS, 0x2c)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(IconName::CircleCheck)
                            .size(px(32.0))
                            .text_color(rgb(SUCCESS)),
                    ),
            )
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child("GPDF Studio is installed"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT_MUTED))
                    .child(self.dir.to_string_lossy().to_string()),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(btn(
                        "setup-finish",
                        "Finish",
                        Btn::Secondary,
                        true,
                        move |_, _, cx| {
                            finish_entity.update(cx, |_, cx| cx.quit());
                        },
                    ))
                    .child(btn(
                        "setup-launch",
                        format!("Launch {APP_NAME}"),
                        Btn::Primary,
                        true,
                        move |_, _, cx| {
                            launch_entity.update(cx, |v, cx| {
                                v.launch_app();
                                cx.quit();
                            });
                        },
                    )),
            )
    }

    fn failed_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let back_entity = cx.entity();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(
                        Icon::new(IconName::CircleX)
                            .size(px(22.0))
                            .text_color(rgb(ERROR)),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child("Installation failed"),
                    ),
            )
            .child(
                panel()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT))
                            .child(self.error.clone().unwrap_or_default()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .child(btn(
                        "setup-back",
                        "Back",
                        Btn::Primary,
                        true,
                        move |_, _, cx| {
                            back_entity.update(cx, |v, cx| {
                                v.screen = Screen::Install;
                                v.error = None;
                                v.progress = 0.0;
                                cx.notify();
                            });
                        },
                    )),
            )
    }

    fn uninstall_screen(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cancel_entity = cx.entity();
        let uninstall_entity = cx.entity();
        div()
            .flex_1()
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child(format!("Remove {APP_NAME}")),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(TEXT_MUTED))
                    .child(
                        "This removes GPDF Studio, including its bundled QPDF engine, \
                         from this PC. Your documents and settings are kept.",
                    ),
            )
            .child(
                div()
                    .rounded_md()
                    .bg(rgb(INPUT_BG))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .px_3()
                    .py(px(9.0))
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child(self.dir.to_string_lossy().to_string()),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(btn(
                        "setup-ucancel",
                        "Cancel",
                        Btn::Secondary,
                        true,
                        move |_, _, cx| {
                            cancel_entity.update(cx, |_, cx| cx.quit());
                        },
                    ))
                    .child(btn(
                        "setup-uninstall",
                        "Uninstall",
                        Btn::Danger,
                        true,
                        move |_, _, cx| {
                            uninstall_entity.update(cx, |v, cx| {
                                let _ = uninstall_from(&v.dir.clone());
                                cx.quit();
                            });
                        },
                    )),
            )
    }
}

impl Render for SetupView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgba(with_alpha(BG, 0xe8)))
            .child(self.titlebar());
        match self.screen {
            Screen::Install => root.child(self.install_screen(cx)),
            Screen::Installing => root.child(self.installing_screen()),
            Screen::Done => root.child(self.done_screen(cx)),
            Screen::Failed => root.child(self.failed_screen(cx)),
            Screen::UninstallConfirm => root.child(self.uninstall_screen(cx)),
        }
    }
}

struct SetupAssets;

const LOGO_SVG: &str = include_str!("../../assets/logo.svg");

/// Themed logo variant: `logo-<accent-hex>.svg` -> SVG with the frame
/// recolored to that accent (installer accent is fixed, so this is the
/// violet logo; kept in sync with `themed_logo_svg` in main.rs).
fn themed_logo_svg(path: &str) -> Option<String> {
    let hex = path.strip_prefix("logo-")?.strip_suffix(".svg")?;
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(LOGO_SVG.replace("#7955ff", &format!("#{hex}")))
    } else {
        None
    }
}

impl gpui_kit::AssetSource for SetupAssets {
    fn load(
        &self,
        path: &str,
    ) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if path == "logo.svg" {
            return Ok(Some(std::borrow::Cow::Borrowed(include_bytes!(
                "../../assets/logo.svg"
            ))));
        }
        if let Some(svg) = themed_logo_svg(path) {
            return Ok(Some(std::borrow::Cow::Owned(svg.into_bytes())));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(
        &self,
        path: &str,
    ) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

fn run_gui(mode: Mode) {
    gpui_kit::application()
        .with_assets(SetupAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let bounds = Bounds::centered(None, size(px(640.0), px(470.0)), cx);
            let result = cx.open_window(
                WindowOptions {
                    window_background: WindowBackgroundAppearance::MicaBackdrop,
                    titlebar: None,
                    window_min_size: Some(size(px(640.0), px(470.0))),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|cx| SetupView::new(cx, mode)),
            );
            if let Err(e) = result {
                eprintln!("failed to open setup window: {e}");
                cx.quit();
            }
            cx.activate(true);
        });
}

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "gpdf-setup.exe".to_string());
    let mode = detect_mode(&args, &exe_name);

    if is_quiet(&args) {
        let code = match mode {
            Mode::Install => {
                let dir = dir_arg(&args).unwrap_or_else(default_dir);
                let (desktop, start_menu, pdf_assoc) = headless_options(&args);
                match install_to(&dir, desktop, start_menu, pdf_assoc, &|_, _| {}) {
                    Ok(_) => 0,
                    Err(e) => {
                        eprintln!("install failed: {e}");
                        1
                    }
                }
            }
            Mode::Uninstall => match uninstall_from(&exe_parent()) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("uninstall failed: {e}");
                    1
                }
            },
        };
        std::process::exit(code);
    }

    run_gui(mode);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_powershell_single_quotes() {
        assert_eq!(ps_quote("a'b"), "'a''b'");
        assert_eq!(ps_quote(r"C:\Program Files\GPDF"), r"'C:\Program Files\GPDF'");
    }

    #[test]
    fn detects_uninstall_mode() {
        let none: Vec<String> = vec![];
        assert_eq!(detect_mode(&none, "gpdf-setup.exe"), Mode::Install);
        assert_eq!(detect_mode(&none, "uninstall.exe"), Mode::Uninstall);
        assert_eq!(detect_mode(&none, "GPDF-Uninstall.exe"), Mode::Uninstall);
        assert_eq!(
            detect_mode(&["--uninstall".to_string()], "gpdf-setup.exe"),
            Mode::Uninstall
        );
        assert_eq!(
            detect_mode(&["--quiet".to_string()], "gpdf-setup.exe"),
            Mode::Install
        );
    }

    /// Collect the quoted tokens in `text` between two markers (the payload
    /// file lists in build.rs / build-installer.ps1 use bare quoted lines).
    fn quoted_between(text: &str, start: &str, end: &str, quote: char) -> std::collections::BTreeSet<String> {
        let from = text.find(start).unwrap_or_else(|| panic!("marker not found: {start}"));
        let rest = &text[from..];
        let upto = rest.find(end).unwrap_or_else(|| panic!("end marker not found: {end}"));
        rest[..upto]
            .split(quote)
            .skip(1)
            .step_by(2)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn payload_lists_stay_in_sync() {
        // The payload file list lives in three places (here, build.rs, and
        // build-installer.ps1); drift means a DLL silently missing from the
        // shipped installer. Guard it.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let payload_names: std::collections::BTreeSet<String> =
            PAYLOAD.iter().map(|(n, _)| n.to_string()).collect();

        let build_rs = std::fs::read_to_string(root.join("build.rs")).unwrap();
        let build_set = quoted_between(&build_rs, "SETUP_PAYLOAD", "];", '"');
        assert_eq!(build_set, payload_names, "build.rs SETUP_PAYLOAD drifted from PAYLOAD");

        let ps1 = std::fs::read_to_string(root.join("scripts/build-installer.ps1")).unwrap();
        let ps1_set = quoted_between(&ps1, "$payloadFiles = @(", ")", '\'');
        let expected: std::collections::BTreeSet<String> = payload_names
            .iter()
            .filter(|n| !matches!(n.as_str(), "gpdf-studio.exe" | "pdfium.dll" | "QPDF-LICENSE.txt"))
            .cloned()
            .collect();
        assert_eq!(ps1_set, expected, "build-installer.ps1 payloadFiles drifted from PAYLOAD");
    }

    #[test]
    fn detects_quiet_flags() {
        assert!(is_quiet(&["--quiet".to_string()]));
        assert!(is_quiet(&["/S".to_string()]));
        assert!(!is_quiet(&["--dir".to_string(), "/data".to_string()]));
    }

    #[test]
    fn headless_options_default_on_and_honor_no_flags() {
        assert_eq!(headless_options(&["--quiet".to_string()]), (true, true, true));
        assert_eq!(
            headless_options(&["--quiet".to_string(), "--no-desktop".to_string(), "--no-pdf-assoc".to_string()]),
            (false, true, false)
        );
        assert_eq!(headless_options(&["/NO-START-MENU".to_string()]), (true, false, true));
    }

    #[test]
    fn uninstall_script_paths_are_unique_per_call() {
        // A fixed %TEMP% name could be planted between write and execute.
        let a = uninstall_script_path();
        let b = uninstall_script_path();
        assert_ne!(a, b);
        assert!(a.to_string_lossy().contains(&std::process::id().to_string()));
        assert!(a.to_string_lossy().ends_with(".ps1"));
    }
}
