# GPDF Studio — Roadmap

- [x] **Phase 0** — Repo inspection, GPUI/QPDF research, architecture proposal
- [x] **Phase 1** — Foundation: `cargo init`, MSVC toolchain (VS 2022 Build Tools + Win11 SDK,
      rustc 1.100.1), `gpui 0.3.0` window spike (builds + launches), domain error model +
      page-range parser (4 unit tests pass), logging.
- [x] **Phase 2** — UI shell: sidebar navigation (11 tools), theme tokens, reusable
      components (button, custom single-line text input, file row w/ `rfd` picker),
      Home page component demo. Builds, tests pass, launches.
- [x] **Phase 3** — QPDF engine: locator (config→sidecar→PATH→install dirs, version ≥11.7),
      `ProcessRunner` trait + std impl + fake, centralized command builders (9 ops),
      exit-code/stderr → `AppError` mapping, encrypt via `@argfile` / decrypt via
      `--password-file` (secrets never in argv, temp files cleaned). 16 unit tests pass;
      all op shapes verified against real QPDF 12.4.1.
- [x] **Phase 4** — Operations in order: Info ✅ → Validate ✅ → Merge ✅ → Split ✅ → Rotate ✅ → Extract ✅ → Attachments ✅ → Overlay ✅ →
      Organize ✅ → Encrypt ✅ → Decrypt ✅ → Optimize ✅ (all 9 tools live)
  - Info: file picker + async inspect (background executor), pages/version/encrypted/
    linearized/size rows, typed errors + expandable details; encrypted files report
    "encrypted, unknown details" until a password prompt exists.
  - Validate: `--check` via background executor; Clean (green) / Warnings (amber,
    exit 3) / Errors (red, exit 2) verdicts with diagnostic lines (capped at 40 shown).
  - Merge: multi-pick (rfd), ordered list w/ Up/Down/Remove, save-dialog output,
    async merge; success reports file count + output page count. Drag-reorder TBD.
  - Split: mode toggle (every page / grouped w/ pages-per-file), output folder picker,
    naming template (must contain `%d`), async split; reports created files + page count.
  - Rotate: angle buttons (90/180/270) + CW/CCW toggle, page-range field validated
    against actual page count, save-dialog output, async rotate; original untouched.
  - Organize: keep-list range field (order/duplicates preserved; removal = omit pages),
    validated vs page count, async; reports pages kept in output.
  - Encrypt: masked user/owner passwords (+confirm, length hint), permission selectors
    (print/editing/extract/annotate/form), AES-256 via `@argfile`; weak-setting warnings
    (empty user/owner, identical passwords) shown in result.
  - Decrypt: masked password via temp `--password-file`, output name auto-derived
    (`<stem>-decrypted.pdf`), always a separate copy; wrong password = typed error.
  - Optimize: linearize toggle + object-stream mode (Generate/Preserve/Disable),
    async; reports input→output size and % change. Structural only, labeled in UI.
- [x] **Phase 5** — Polish (v1): settings persistence ✅, shared panel styling ✅,
      Info password prompt ✅, live error-scenario pass (corrupt/wrong-password/20-page
      merge+optimize) ✅, `DEVELOPMENT.md` + distribution notes ✅, CI workflow ✅
      (`.github/workflows/build.yml`, first run will prove Linux), release build ✅
      (`target\release\gpdf-studio.exe` launches).
  - Drag-and-drop: OS file drops wired via GPUI `ExternalPaths` (Merge appends all
    PDFs; single-file tools take the first PDF). Internal list drag-reorder done
    (`on_drag::<usize>` + preview view + `on_drop` on rows; Up/Down retained).
  - Arabic/RTL: `Lang` + `tr(en, ar)` infrastructure, Tool titles/descriptions,
    Settings and tool-view strings localized via `tr()`, shell mirrors
    (sidebar right) in Arabic. The Arabic UI is disabled in the shell
    (forced English) by user request until further notice; the i18n/RTL
    infrastructure remains dormant in the tree for re-enabling.
  - Light theme: `Theme` token fns switch dark/light live from Settings
    (persisted `theme`/`lang` in settings.json).
  - Deferred: screenshot/accessibility audit, full string localization.
  - Later: recent files + operation history on Home ✅, auto-suggested output
    names ✅, open-with from Explorer (CLI args + installer ProgId) ✅, cancel
    running operations ✅, batch mode (all applicable tools) ✅,
    encrypt/optimize presets ✅, page-range chips + live preview ✅,
    Metadata & Page Labels tool ✅, window-bounds persistence ✅, system
    light/dark theme ✅, open-output-after-success ✅, tooltips ✅,
    last-used options per tool ✅, installer PDF-assoc toggle ✅, modal
    Ctrl+K palette (scroll/click/keyboard isolation + occlude) ✅,
    Render & Extract tool via Pdfium (PNG/text/images/watermark) ✅,
    visual page-picker with thumbnails (Organize/Extract) ✅, Ctrl+K
    palette keyboard navigation ✅. Arabic UI infrastructure (i18n/RTL
    shaping) exists but is disabled in the shell (forced English) by
    user request until further notice.
  - Later still: visual page-picker extended to Rotate ✅, page-preview
    toggle (auto-off over 50 pages) ✅, reduce-motion setting ✅, Tab/Shift+Tab
    field navigation ✅, shell split (overlays/toasts modules) ✅,
    event-driven toasts (no more 300ms polling) ✅, shared RunState status
    panels for simple tools ✅.
  - 2026-12 audit fixes ✅: Change… replaces (not appends) the input and
    Clear drops the stale output; Pdfium dev fallback is debug-only and
    absolute; Render/Extract refuse overwrites and Watermark honors Cancel;
    encrypted range probes pass the password; a cancel during a probe is
    not swallowed by the follow-up run; Split rejects multi-`%d` templates
    and guards overwrites without a page count; installer uninstall uses a
    unique script, stops the app, and `--quiet` honors `--no-desktop` /
    `--no-start-menu` / `--no-pdf-assoc`; thumbnail cache pruned after 7
    days; portable zip copies an explicit QPDF DLL list.
  - Still deferred: OCR (explicitly postponed by request; needs a bundled
    Tesseract sidecar), full screen-reader accessibility (GPUI limits;
    keyboard flows + tooltips covered).
  - Packaging: `scripts/package-windows.ps1` builds release + stages folder/zip,
    optionally bundling QPDF sidecar (verified: empty PATH still finds it).
    `dist/gpdf-studio-0.1.0-win64.zip` (8.2 MB with QPDF) produced locally.
  - Settings: persisted QPDF path (`%APPDATA%/gpdf-studio/settings.json` via `dirs`),
    live-applied through a shared `EngineHandle` (all views re-read per run);
    status panel shows executable + version, or install guidance when missing.
  - Home: real tool-card grid navigating to each tool (Phase-2 demo removed).
  - Shared `Theme::panel()` for all status panels; Info gained an optional masked
    password (temp `--password-file`): encrypted files now fully inspect, wrong
    password = typed error (verified live vs QPDF 12.4.1).
