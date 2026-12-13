# Modern Installer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build `dist\GPDF-Studio-Setup-<version>-win64.exe` — a modern single-window Rust installer with QPDF embedded, per-user install, shortcuts, registry entry, and a working uninstaller.

**Architecture:** New self-contained bin target `src/bin/gpdf-setup.rs` (gpui-kit UI identical in spirit to the app: Mica + dark + violet). Payload files staged in `installer/payload/` are embedded with `include_bytes!`. Install/uninstall logic is plain functions (`install_to`, `uninstall_from`) shared by the GUI and a `--quiet` CLI mode used for testing.

**Tech Stack:** Rust 2024, gpui-kit 0.12 (existing dep), `rfd` folder picker, `dirs`, PowerShell `WScript.Shell` shortcuts, `reg.exe`.

**Spec:** `docs/superpowers/specs/2026-12-11-installer-design.md`

## Global Constraints
- No new dependencies.
- Per-user only (HKCU, `%LOCALAPPDATA%`) — never require elevation.
- App must keep working when qpdf sits next to the exe (already supported by `locate.rs`).
- Plain `cargo build` must not break when `installer/payload/` is empty (placeholders via `build.rs`).
- English UI only (matches current app state).

## Review Focus
- Setup built from a stale/empty payload silently shipping a broken installer → script asserts payload sizes before building `--bin gpdf-setup`, and the binary itself guards payload size at install time.
- `uninstall.exe` locked while running → detached delayed `cmd` cleanup; folder removal verified end-to-end.
- App already running → file write fails with a clear error instead of a half-install claim.
- Custom install dir containing unrelated user files → uninstall deletes only known filenames, then removes the folder only if empty.
- Shortcut/registry failures → install still succeeds (best-effort), files are the critical part.

---

### Task 1: Payload placeholders + gitignore

**Files:**
- Modify: `build.rs`
- Modify: `.gitignore`

**Interfaces:**
- Produces: `installer/payload/` containing empty files listed in `PAYLOAD_NAMES` (Task 2) so `include_bytes!` compiles on a clean checkout.

- [ ] Extend `build.rs`: create `installer/payload/` and any missing payload files as empty; keep existing icon logic untouched.
- [ ] Add `/installer/payload/` to `.gitignore`.
- [ ] Run `cargo check` — passes with empty payloads.

### Task 2: Installer core logic (no UI yet)

**Files:**
- Create: `src/bin/gpdf-setup.rs`

**Interfaces:**
- Produces:
  - `const PAYLOAD: &[(&str, &[u8])]` — name + embedded bytes for each staged file.
  - `fn install_to(dir: &Path, desktop: bool, start_menu: bool, progress: &dyn Fn(f32, &str)) -> Result<PathBuf, String>` — writes payload, copies self to `uninstall.exe`, creates shortcuts, registers HKCU uninstall key; returns path to `gpdf-studio.exe`.
  - `fn uninstall_from(dir: &Path) -> Result<(), String>` — deletes shortcuts + registry key immediately, spawns detached delayed cleanup that deletes known files and the folder.
  - `fn detect_mode(args: &[String], exe_name: &str) -> Mode` where `Mode::{Install, Uninstall}`.
  - `fn ps_quote(s: &str) -> String` — single-quote escaping for the PowerShell shortcut script.
  - `main()`: `--quiet`/`/S`/`--silent` → headless `install_to`/`uninstall_from` + exit code; `--dir <path>` overrides install dir; otherwise launches GUI (Task 3 stub `run_gui()` for now).

- [ ] Write failing tests: `ps_quote("a'b") == "'a''b'"`; `detect_mode` returns Uninstall for `--uninstall` and for exe name `uninstall.exe`, Install otherwise.
- [ ] Run `cargo test --bin gpdf-setup` — fails (functions missing).
- [ ] Implement core: payload array (guards empty `gpdf-studio.exe` payload), `install_to`, `uninstall_from`, shortcut/registry helpers, headless `main`.
- [ ] Run `cargo test --bin gpdf-setup` — passes.

### Task 3: Modern installer GUI

**Files:**
- Modify: `src/bin/gpdf-setup.rs`

**Interfaces:**
- Consumes: `install_to`, `uninstall_from`, `detect_mode` from Task 2.
- Produces: `run_gui(mode: Mode)` — 640×470 window, custom titlebar (logo, min/close, drag), screens: install (folder row + Browse via `rfd::FileDialog::pick_folder`, two toggles, big Install button, progress bar + status, error banner), done (success icon, Launch + Finish), uninstall (confirm → Uninstall/Cancel → quit after spawning cleanup). Install runs on a thread; view polls shared state every 100 ms via `cx.spawn` timer.

- [ ] Implement view + screens per spec sketch; theme constants copied from app `theme.rs` (dark values only).
- [ ] `cargo build --release --bin gpdf-setup` compiles (empty payload OK).

### Task 4: Build script

**Files:**
- Create: `scripts/build-installer.ps1`

**Interfaces:**
- Consumes: `target\release\gpdf-studio.exe`, qpdf from PATH or newest `C:\Program Files\qpdf*`.
- Produces: `installer\payload\*` (asserted non-empty, app exe size matches target), then `dist\GPDF-Studio-Setup-<version>-win64.exe`.

- [ ] Script: build app → stage payload (app exe, `qpdf.exe`, `qpdf30.dll`, VC runtime DLLs, generated `QPDF-LICENSE.txt`) → build `--bin gpdf-setup` → copy out with version from `Cargo.toml` → print size.
- [ ] Run it; confirm output exists and is > 20 MB.

### Task 5: End-to-end verification

**Files:**
- None (commands only; temp install under `%TEMP%\gpdf-e2e`)

- [ ] Headless install: `dist\GPDF-Studio-Setup-*.exe --install --quiet --dir %TEMP%\gpdf-e2e\GPDF Studio` → exit 0; assert app exe, `qpdf.exe`, `qpdf30.dll`, `uninstall.exe`, shortcuts, and HKCU key exist; run installed `qpdf.exe --version` (≥ 11.7).
- [ ] Smoke-launch installed `gpdf-studio.exe` and the setup GUI; both stay alive ≥ 3 s without crashing, then terminate.
- [ ] Headless uninstall via installed `uninstall.exe --uninstall --quiet`; wait, assert dir, shortcuts, and registry key are gone.
- [ ] `cargo test` (whole workspace) still green; `git status` shows only intended files.

### Task 6: Commit

- [ ] `git add` the new/modified files (not `installer/payload/` contents, not `dist/`).
- [ ] Commit: `feat: modern Rust installer with bundled QPDF`.
