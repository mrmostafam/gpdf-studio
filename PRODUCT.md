# Product

<!-- impeccable:product-schema 1 -->

## Platform

windows

Native Windows 10/11 desktop app (Rust / GPUI, MSVC) — not web or mobile.
Confirmed by the user during init; impeccable's template values
(`web`/`ios`/`android`/`adaptive`) do not cover this platform, so the
truthful value is recorded instead.

## Users

Primary users are everyday Windows users doing occasional, everyday PDF
jobs on their own documents: merge, split, extract or reorganize pages,
rotate, protect, optimize, inspect, or pull text/images out of a PDF.
Design should optimize for simple, fast, trustworthy completion of that
job over power features. (Confirmed during init.)

## Product Purpose

GPDF Studio is a fast, fully offline desktop app that puts everyday PDF
work in one place — 15 tools across Edit & Organize, Protect & Optimize,
and Inspect (see Capabilities). It exists so a user can finish a PDF job
locally, in one app, without uploading the file anywhere, opening an
account, or risking the original. Success means the job is done quickly
and predictably, with a separate output file the user can trust.

## Positioning

The mechanism a neighboring product could not truthfully copy:

- Fully on-device: no uploads, cloud, or account. Everything runs
  locally through QPDF (≥ 11.7), with Pdfium only for Render & Extract.
- The original file is never modified; every tool writes a separate
  output file.
- Fifteen tools in one native app, with batch mode, drag-and-drop
  (including Explorer **Open with → GPDF Studio**), and keyboard-first
  flow.
- Arabic/RTL support and accessibility/keyboard commitments are part of
  the positioning to preserve and finish (current state and gaps are
  recorded under Capabilities and Accessibility below; Arabic needs
  rework before it can be claimed as shipped).

## Operating Context

- Windows 10/11 desktop; files arrive via file pickers, drag-and-drop,
  or Explorer Open-with (command-line args).
- QPDF is bundled by the installer (`gpdf-setup.exe`) next to the app;
  otherwise it is found via Settings → QPDF path → folder next to the
  exe → `PATH` → `C:\Program Files\qpdf*`. Render & Extract uses the
  bundled `pdfium.dll`.
- Batch tools (Rotate, Optimize, Encrypt, Decrypt, Extract, Organize,
  Split, Overlay, Attachments add) write one output
  (`<name>-<suffix>.pdf`) next to each input.
- Settings persist in `%APPDATA%/gpdf-studio/settings.json`
  (QPDF path, theme, language, window bounds, last-used options).

## Capabilities and Constraints

Tools (15): Merge · Split · Extract Pages · Organize Pages ·
Attachments · Overlay/Underlay · Rotate · Render & Extract (Pdfium) ·
Encrypt (AES-256 + permissions) · Decrypt · Optimize · PDF Information ·
Validate · Deep Inspect (objects/xref/QDF) · Metadata & Page Labels.

Durable constraints:

- Windows 10/11; QPDF ≥ 11.7 and Pdfium (`pdfium.dll`) required for the
  Render tool; the rest of the engine runs through QPDF.
- Offline only: no uploads, cloud sync, or account.
- Originals are never modified; outputs are always separate files.
- Passwords never travel through argv or logs (QPDF `@argfile` /
  `--password-file` temp files, cleaned up).
- Arabic: `Lang` (En/Ar), `tr(en, ar)`, RTL layout and visual shaping,
  and localized tool titles/descriptions exist, but per
  `docs/ROADMAP.md` Arabic is currently disabled in the shell (forced
  English) pending a rework, and tool-internal strings are only partly
  localized. Timeline to finish is undecided.
- OCR is explicitly postponed (would need a bundled Tesseract sidecar);
  do not assume it.
- Architecture must stay layered (domain → application → infrastructure
  → presentation); Render & Extract is the one documented exception to
  the QPDF engine boundary.

## Brand Commitments

- Name: GPDF Studio (crate `gpdf-studio`, installer `gpdf-setup.exe`).
- Logo assets: `assets/logo.svg` and `assets/logo.ico`. The SVG logo's
  frame is recolored to the user's current accent at runtime.
- Existing theme commitments: dark/light following the Windows setting,
  with accent presets (violet default, blue, emerald, amber, rose,
  system accent).

## Evidence on Hand

- `README.md` (product summary, requirements, tool list, shortcuts).
- `docs/ARCHITECTURE.md`, `docs/DEVELOPMENT.md`, `docs/QPDF_COVERAGE.md`,
  `docs/QPDF_INTEGRATION.md`, `docs/ROADMAP.md`.
- `screenshotE.png`, `att2.pdf` (sample files in the repo root).
- `assets/logo.svg`, `assets/logo.ico`; installer in `installer/` and
  `scripts/build-installer.ps1`.

No testimonials, pricing, benchmarks, or user-research evidence are on
hand; do not fabricate any.

## Product Principles

1. Private by default: fully offline, no account, and the original file
   is never touched.
2. Everyday jobs, one app: optimize for simple, fast, predictable
   completion of common PDF tasks rather than feature sprawl.
3. Respect the file and the secret: separate outputs, predictable batch
   naming, and passwords that never reach argv or logs.
4. Accessible and bilingual by intent: keyboard flows, WCAG AA contrast,
   reduce-motion, and Arabic/RTL finished rather than dropped.

## Accessibility & Inclusion

- WCAG AA contrast is a tested commitment: theme text, muted/dim text,
  status colors, and on-accent text are asserted ≥ 4.5:1 in both dark
  and light modes (`src/presentation/theme.rs` tests).
- Keyboard-first flows: `Ctrl+K` tool search, `Ctrl+1…9` tool jump,
  `Ctrl+Tab`/`Ctrl+Shift+Tab` tool switching, Tab/Shift+Tab field
  navigation; a reduce-motion setting exists.
- Arabic/RTL: infrastructure exists (see Capabilities) but is currently
  disabled in the shell pending rework — an open gap, not a shipped
  claim.
- Full screen-reader accessibility is deferred (GPUI limitations per
  `docs/ROADMAP.md`); keyboard flows and tooltips cover the interim.
