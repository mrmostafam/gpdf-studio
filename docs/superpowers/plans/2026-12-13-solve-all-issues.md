# Solve All Issues Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix every usability/shape/capability/internal issue found in the 2026-12-13 audit, except Arabic/RTL (explicitly out of scope).

**Architecture:** English-only UI stays forced in shell. Shared helpers land first (suggested output names, recent/history in config, page-range hint, cancel token through the runner trait), then each view wires them mechanically. New capability (metadata/page-labels) follows existing Clean Architecture layers. No new dependencies.

**Tech Stack:** Rust 2024, GPUI Kit 0.12 (pinned), QPDF 12.4.1 external CLI, serde_json already present.

**Spec:** The audit + 5-phase plan presented in conversation 2026-12-13 (user approved: all issues, no Arabic/RTL; renderer-based tools excluded).

## Global Constraints

- Arabic/RTL: do not touch, do not enable, do not delete the dormant i18n code.
- Passwords never in argv/logs (existing `@argfile`/`--password-file` rule unchanged).
- Originals never modified; outputs always separate files (existing rule).
- Baseline before changes: `cargo test` = 31 passed (28 lib + 3 setup).
- Working tree was dirty (31 modified + untracked installer) before this plan; phase 0 = verify baseline green, do not commit user WIP without asking.

## Review Focus

- Suggested output path equals input path (same stem+suffix bug) → overwrite refusal by engine; test suggest fn.
- Cancel token left set after one cancelled run poisons the next run → engine resets token at run start; test with FakeRunner.
- Recent/history persistence must not clobber theme/accent/qpdf_path (SettingsView rebuilds whole struct) → always load-modify-save.
- Metadata update JSON must use `u:` string prefix and a fresh object id `maxobjectid+1`; verified live against QPDF 12.4.1 spike 2026-12-13.
- Batch outputs colliding (two inputs same stem different dirs) → per-file suggested output in each input's own dir.

---

### Task 1: Pure helpers — suggested output, recent/history, CLI pdf args

**Files:**
- Modify: `src/infrastructure/config.rs` (Settings += `recent_files`, `history`; pure push helpers with caps)
- Modify: `src/presentation/components/file_row.rs` (`pub fn suggest_output(input, suffix) -> PathBuf`)
- Modify: `src/presentation/components/drop.rs` (`pdf_paths_from_args`)

**Interfaces:**
- Produces: `config::push_recent(&mut Vec<PathBuf>, PathBuf)`, `config::HistoryEntry { tool, input, output, ok }`, `config::push_history(...)`, `file_row::suggest_output(&Path, &str) -> PathBuf`, `drop::pdf_paths_from_args(&[String]) -> Vec<PathBuf>`

- [ ] Step 1: Write failing tests in each file's `#[cfg(test)]` (suggest path next to input with `-suffix.pdf`; recent dedupes + caps at 10; history caps at 20; args filter keeps only `.pdf` case-insensitive, skips flags)
- [ ] Step 2: Run `cargo test` — FAIL (functions missing)
- [ ] Step 3: Implement minimal helpers
- [ ] Step 4: Run `cargo test` — PASS (all prior 31 still green)

### Task 2: Wire recent + auto-output + history into views and shell

**Files:**
- Modify: `src/presentation/components/ui.rs` (`record_recent(&Path)`, `record_history(tool, Option<&Path>, Option<&Path>, bool)` — load-modify-save, best-effort)
- Modify: views `split, rotate, organize, extract, overlay, attachments, encrypt, optimize, merge, info, validate, inspect, decrypt` — `set_picked` records recent + sets suggested output when empty; success arms record history
- Modify: `src/presentation/shell.rs` (`deliver` records recent; `pub(crate) fn offer_drop(Vec<PathBuf>)` for Home recent clicks)
- Modify: `src/presentation/home.rs` (Recent files section from config; click → `offer_drop`; clicking a history row reveals output folder)

**Interfaces:**
- Consumes: Task 1 helpers. Produces: Home shows recent files; every tool pre-fills output.

- [ ] Step 1: `cargo test` baseline still green after wiring (compile is the test for views)
- [ ] Step 2: Implement wiring per view (mechanical, suffix per tool: merged/rotated/organized/extracted/stamped/encrypted/optimized/with-attachment; Split output_dir = input parent)
- [ ] Step 3: Run `cargo test` — PASS; manual smoke: launch app later at final verification

### Task 3: Open-with from Explorer + installer ProgId

**Files:**
- Modify: `src/main.rs` (collect `env::args().skip(1)` pdfs via `pdf_paths_from_args`, pass into `ShellView::new_with_files`)
- Modify: `src/presentation/shell.rs` (`new` delegates; initial pdfs → `pending_drop` so Home picker opens)
- Modify: `src/bin/gpdf-setup.rs` (register `HKCU\Software\Classes\GPDFStudio.PDF` shell open command + `.pdf\OpenWithProgids`; delete on uninstall)

- [ ] Step 1: Test `pdf_paths_from_args` (in Task 1) — already red/green there
- [ ] Step 2: Implement wiring + registry add/remove using existing `quiet_command`/`reg_add_sz` helpers
- [ ] Step 3: `cargo test` PASS (setup binary tests still green)

### Task 4: TextInput Ctrl+A/C/X

**Files:**
- Modify: `src/presentation/components/text_input.rs` (actions `SelectAll, Copy, Cut`; `select_all: bool` flag: backspace/delete clear all, paste replaces all, copy writes clipboard, any cursor move clears flag; `selected_text_range` reports full range when flag set)
- Modify: `src/main.rs` (bind `ctrl-a`, `ctrl-c`, `ctrl-x`; keep existing `ctrl-v`)

- [ ] Step 1: Compile-driven steps (widget has no unit harness); keep behavior: masked inputs copy shows bullets? No — copy copies real content only when not masked; masked copy is a no-op (security).
- [ ] Step 2: Implement; `cargo test` PASS

### Task 5: Cancel support (runner → engine → views)

**Files:**
- Modify: `src/infrastructure/qpdf/runner.rs` (trait += `run_cancellable(exe, args, &AtomicBool)` default delegates; StdRunner: spawn + drain threads + poll `try_wait`, kill on cancel → `AppError::Cancelled`)
- Modify: `src/application/engine.rs` (trait `PdfEngine` += `cancel_token() -> Arc<AtomicBool>`, `request_cancel()`, `reset_cancel()` defaults)
- Modify: `src/infrastructure/qpdf/engine.rs` (own token field; reset at run start; pass token to runner; all 3 run sites)
- Modify: `src/presentation/components/ui.rs` (`status_running_cancel(msg, id, on_cancel)`)
- Modify: all views with a Running arm (swap to cancel variant; closure locks engine handle and calls `request_cancel`)

- [ ] Step 1: Failing test: FakeRunner-based engine test — preset token true → `run` returns `Err(Cancelled)` without calling runner; after `reset_cancel`, run proceeds
- [ ] Step 2: Implement runner/engine; test PASS
- [ ] Step 3: Wire cancel buttons; `cargo test` PASS

### Task 6: Page-range preview + chips + page count

**Files:**
- Modify: `src/domain/page_range.rs` (`expand(&self, total: u32) -> Vec<u32>` pure, testable — honors order/duplicates/excludes/z/rN)
- Modify: `src/application/info.rs` (`get_page_count(engine, path) -> AppResult<Option<u32>>`, single Info op)
- Modify: `src/presentation/components/ui.rs` (`page_range_hint(text, Option<u32>) -> Div` live parse/preview line)
- Modify: views `organize, extract, rotate` (+ `overlay` ranges where present): `page_count` field fetched on pick (spawn in `set_picked`-with-cx), chips set range text (All=`1-z`, Odd=`1,3,5...` needs count — disabled until known, Even likewise), hint under field; action button disabled-gate via existing fail path kept, but hint shows error before click

- [ ] Step 1: Failing tests for `expand` (order, duplicates, exclude, z, rN, reversed range 7-3)
- [ ] Step 2: Implement `expand` + `get_page_count` + hint
- [ ] Step 3: Wire organize/extract/rotate; `cargo test` PASS

### Task 7: Presets (Encrypt + Optimize)

**Files:**
- Modify: `src/domain/operation.rs` (`Permissions::preset_full/restrict_editing/restrict_copy`, `OptimizePreset` mapping fn returning the Optimize field tuple) + tests
- Modify: views `encrypt.rs`, `optimize.rs` (segmented preset row applying domain presets; manual toggles still work after)

- [ ] Step 1: Failing tests: each preset's key fields (restrict_copy ⇒ extract=false, print=Low…)
- [ ] Step 2: Implement + wire; `cargo test` PASS

### Task 8: Batch v1 (Rotate, Optimize, Encrypt, Decrypt, Extract, Organize)

**Files:**
- Modify: those six views: `picked: Vec<PathBuf>` list UI reusing `picked_file_card` rows with remove; background work loops application fn per file with `suggest_output(file, suffix)`; Done report aggregates `{done, failed}` counts; history recorded once per file (Task 2 helper)
- Modify: `src/presentation/shell.rs` `deliver`/`files_for_tool` (batch tools receive all dropped pdfs, not just first) + `drop.rs` test update

- [ ] Step 1: Update `files_for_tool` tests first (red), then implement routing
- [ ] Step 2: Wire one view (Rotate) fully, verify pattern, replicate to other five
- [ ] Step 3: `cargo test` PASS

### Task 9: Metadata edit + Page Labels (new tool)

**Files:**
- Modify: `src/domain/operation.rs` (`Operation::Json{input,password}`, `Operation::UpdateInfo{input,output,fields: Vec<(String,String)>}`, `Operation::SetPageLabels{input,output,specs: Vec<String>}`)
- Modify: `src/infrastructure/qpdf/commands/transform.rs` (args builders + tests; labels: `--set-page-labels spec... -- in out`; update-info handled in engine)
- Modify: `src/infrastructure/qpdf/parse.rs` (`info_fields_from_json(&str) -> Vec<(String,String)>`, `build_info_update_json(&str, &[(String,String)]) -> AppResult<String>` pure + tests; strings encoded `u:...`, info object id = trailer `/Info` or `maxobjectid+1`)
- Modify: `src/infrastructure/qpdf/engine.rs` (UpdateInfo: two-step run — export v2 JSON, merge, temp file, `--update-from-json=`)
- Modify: `src/application/info.rs` (`get_metadata(engine,path)`) + new `src/application/metadata.rs` (`update_metadata`, `set_page_labels` use cases + reports) + `src/application/mod.rs`
- Create: `src/presentation/views/metadata.rs` (tool page: fields Title/Author/Subject/Keywords/Creator + labels spec input e.g. `1:r,5:D`, segmented mode, prefill via `get_metadata`)
- Modify: `src/presentation/state.rs` (Tool::Metadata in INSPECT section), `sidebar.rs` icon, `shell.rs` (entity + deliver arm), `views/mod.rs`, `home.rs` group

- [ ] Step 1: Failing pure tests for `build_info_update_json` (existing Info preserved, new Info object when absent, empty value deletes key, `u:` prefix) and label args
- [ ] Step 2: Implement domain→infrastructure→application; tests PASS
- [ ] Step 3: Wire UI; `cargo test` PASS; live-verify with real QPDF on a temp copy (spike already proven 2026-12-13)

### Task 10: Shared status-panel dedupe (simple views only)

**Files:**
- Modify: `src/presentation/components/ui.rs` (`RunState<R>` + `simple_status_panel(...)` used by merge/split/rotate/organize/extract/encrypt/decrypt/optimize/overlay status panels; custom Done views — info/validate/inspect/attachments — keep their panels)

- [ ] Step 1: Behavior-preserving swap per view; `cargo test` PASS after each view

### Task 11: Docs

**Files:**
- Create: `README.md` (what it is, tools, build, QPDF requirement/installer, shortcuts)
- Modify: `docs/ARCHITECTURE.md` (GPUI Kit 0.12 exact pin, presentation modules), `docs/ROADMAP.md` (check off history/batch/cancel/metadata/labels), `docs/QPDF_COVERAGE.md` (JSON metadata + page labels ✅)

- [ ] Step 1: Write docs; `cargo test` PASS; fresh `cargo build --release` + launch smoke if environment allows

## Execution Order & Notes

Tasks 1→2→3 are the critical path (helpers first). 4, 6, 7, 10 are independent and can slot anywhere after 1. 5 before 8 (batch needs cancel). 9 is self-contained after 1. 11 last. Shell split/toast-polling replacement: deliberately skipped (low user value, high churn risk vs the dirty tree) — recorded here so it is a decision, not an omission.
