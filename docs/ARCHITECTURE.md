# GPDF Studio — Architecture

Clean Architecture in a single binary crate; dependencies point inward.

```
main.rs            composition root: logging + GPUI app wiring
domain/            pure models & rules (no GPUI, no processes)
  error.rs         AppError: user message + expandable technical details
  operation.rs     Operation enum (pure data), permissions, object-stream mode
  page_range.rs    QPDF page-range parse/validate/render (+ unit tests)
application/       use cases over the PdfEngine trait (one module per tool;
                   Render/Extract talks to Pdfium directly — the one exception)
infrastructure/    QPDF locator/runner/command builders, config, logging, platform
presentation/      GPUI shell, sidebar, components, theme tokens, per-tool views
```

Rules:

- Presentation never builds QPDF arguments or touches `std::process`.
- Passwords travel via `@argfile` / `--password-file` temp files — never argv, never logs (redacted via `infrastructure::logging::redact`).
- GPUI Kit pinned exact (`gpui-kit = "=0.12.0"` in Cargo.toml); presentation isolated so upstream churn stays contained.
- Aim for small, focused files split by responsibility (the shell and a few views exceed ~200 lines; split on next touch when practical).
