# GPDF Studio

A fast, offline desktop app for everyday PDF work — merge, split, edit pages,
protect, optimize, and inspect PDFs — powered by [QPDF](https://github.com/qpdf/qpdf).
Everything runs locally: no uploads, no cloud, no account. The original file
is never modified; every tool writes a separate output file.

**Requirements:** the release installers are self-contained — QPDF and
Pdfium are bundled, nothing else to download:

- **Windows 10/11:** `GPDF-Studio-Setup-<version>-win64.exe` (per-user setup
  with shortcuts and Explorer "Open with" registration).
- **Ubuntu:** `gpdf-studio_<version>_amd64.deb` (`sudo apt install ./file.deb`).
- **Fedora:** `gpdf-studio-<version>-1.x86_64.rpm` (`sudo dnf install ./file.rpm`).

For development builds without the bundled copy, GPDF finds QPDF ≥ 11.7 via
Settings → QPDF path → the folder next to the exe → `PATH` →
`C:\Program Files\qpdf*`.

## Tools (15)

| Group | Tools |
|---|---|
| Edit & Organize | Merge · Split · Extract Pages · Organize Pages · Attachments · Overlay/Underlay · Rotate · Render & Extract (Pdfium) |
| Protect & Optimize | Encrypt (AES-256 + permissions) · Decrypt · Optimize |
| Inspect | PDF Information · Validate · Deep Inspect (objects/xref/QDF) · Metadata & Page Labels |

Batch: Rotate, Optimize, Encrypt, Decrypt, Extract, Organize, Split,
Overlay, and Attachments (add-attachment) accept several files at once —
one output (`<name>-<suffix>.pdf`) is written next to each input. Drag &
drop works everywhere, and PDFs can be opened from Explorer via
**Open with → GPDF Studio**.

The Render & Extract tool (pages → PNG, text extraction, embedded-image
extraction, watermark + page numbers) uses Pdfium (`pdfium.dll`, bundled
by the installer next to the app); everything else runs through QPDF.

## Keyboard shortcuts

- `Ctrl+K` — search tools · `Ctrl+1…9` — jump to a tool
- `Ctrl+Tab` / `Ctrl+Shift+Tab` — next/previous tool
- `Ctrl+A/C/X/V` — text editing in fields

## Build from source

```powershell
cargo test            # unit tests (a live QPDF round-trip test runs if qpdf is on PATH)
cargo run             # debug build (console visible)
cargo build --release # GUI-only release build (no console window)
scripts\build-installer.ps1  # stage payload + build the installer
```

Toolchain: stable Rust (edition 2024) + MSVC. See `docs/DEVELOPMENT.md`.

## Layout

Clean Architecture in one crate — dependencies point inward:
`domain` (pure models/rules) → `application` (use cases over a `PdfEngine`
trait) → `infrastructure` (QPDF locator/runner/command builders, config,
logging) → `presentation` (GPUI shell, theme, per-tool views). Passwords
never travel through argv or logs (`@argfile` / `--password-file` temp
files). The Render & Extract tool is the one exception to the QPDF engine
boundary: `application/render.rs` calls Pdfium directly (bound once per
process from the bundled `pdfium.dll`). Details: `docs/ARCHITECTURE.md`,
capability matrix in `docs/QPDF_COVERAGE.md`.
