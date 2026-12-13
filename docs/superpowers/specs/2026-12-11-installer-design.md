# GPDF Studio Modern Installer — Design

**Intent:** Ship a single-file modern installer (`GPDF-Studio-Setup-<version>-win64.exe`)
with a non-traditional UI matching the app's look (Mica backdrop, dark canvas,
violet accent `#7c5cff`), and with QPDF bundled inside so the installed app works
with zero extra setup.

## Goals
- One setup `.exe` containing: `gpdf-studio.exe`, `qpdf.exe`, `qpdf30.dll`, the
  VC++ runtime DLLs qpdf needs, and `QPDF-LICENSE.txt` (Apache 2.0 notice).
- Per-user install (no UAC): default `%LOCALAPPDATA%\Programs\GPDF Studio`,
  folder picker to change it.
- Options: Desktop shortcut, Start-menu shortcut (both default on). The
  success screen offers **Launch GPDF Studio** / Finish.
- Live progress (bar + current file name) while copying.
- Registers in Windows Settings → Apps (HKCU `Uninstall\GPDFStudio`) with a
  working `uninstall.exe` (a copy of the setup binary in the install dir).
- Uninstall removes files, shortcuts, and the registry key.
- Headless mode for scripting/testing: `--install --quiet [--dir <path>]`,
  `--uninstall --quiet`.

## Non-goals
- No compression (payload embedded raw via `include_bytes!`; setup ~30 MB).
  No new dependencies — `gpui-kit`, `rfd`, `dirs` already in `Cargo.toml`.
- No admin install, no MSI, no auto-update, no silent-install UI beyond the
  `--quiet` CLI flags above, no Arabic UI (app UI is English-only right now —
  `ShellView::new` forces `Lang::En`).

## Approach chosen
Custom Rust binary `src/bin/gpdf-setup.rs` (self-contained: own minimal
theme constants/buttons, since a second bin target can't import the app's
`crate::` modules). Alternatives rejected: Inno Setup / NSIS (traditional
wizard look, external tooling).

Build flow (`scripts/build-installer.ps1`):
1. `cargo build --release` (app).
2. Stage payload into `installer/payload/` from `target/release` + the newest
   `C:\Program Files\qpdf*` found on PATH/`Program Files`.
3. `cargo build --release --bin gpdf-setup` (embeds payload).
4. Copy to `dist\GPDF-Studio-Setup-<version>-win64.exe`.

`build.rs` creates empty placeholder payload files when missing so plain
`cargo build` still works; the setup binary refuses to install an
empty payload with a clear error.

## How it works
- **Locate:** the app already finds `qpdf.exe` next to its own exe
  (`src/infrastructure/qpdf/locate.rs`), so bundling is just co-location.
- **Shortcuts:** created via one PowerShell `WScript.Shell` call (best-effort).
- **Registry:** `reg.exe add` under HKCU (no admin). Pattern already used in
  `theme.rs` (`reg query` for accent color).
- **Uninstall:** UI confirm → spawn a detached PowerShell cleanup script
  that waits ~2 s (lets `uninstall.exe` exit and unlock itself), deletes the
  known payload files + `uninstall.exe`, removes the (now empty) folder,
  exits. Shortcuts and the registry key are deleted immediately before
  spawning. (A temp `.ps1` is used because quoting paths with spaces
  through `cmd /c` mangles them.)
- **Progress:** install runs on a std thread writing to a shared
  `Arc<Mutex<...>>`; the view polls it with `cx.spawn` + timer (same pattern
  as the toast polling in `shell.rs`).

## Edge cases
- App running during install/reinstall → locked exe → error banner with retry.
- Empty/missing payload (dev build) → guard error, no partial success claim.
- Install dir on a drive without space → io error surfaces in the banner.
- Uninstall when files were manually deleted → all deletions best-effort.
