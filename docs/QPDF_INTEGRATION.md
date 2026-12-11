# QPDF Integration

Verified against QPDF 12.4.1 (`qpdf --help=<topic>` + live runs).

## Exit codes
0 = clean, 2 = errors (not processed), 3 = warnings only. We treat 3 as success
with diagnostics in `stderr`.

## Command shapes (centralized in `infrastructure/qpdf/commands/`)
| Op | Args |
|---|---|
| Info | `in --json` |
| Validate | `in --check` |
| Merge | `--empty --pages --file=a --file=b -- out` |
| Split | `in --split-pages=n dir/name-%d.pdf` |
| Organize | `--empty --pages --file=in --range=1-3,5 -- out` |
| Rotate | `in --rotate=+90:1-z out` |
| Encrypt | `--encrypt --user-password=… --owner-password=… --bits=256 --print=low --extract=n --modify=form --annotate=y --form=y -- in out` via `@argfile` |
| Decrypt | `--password-file=<tmp> --decrypt in out` |
| Optimize | `in --linearize --object-streams=generate --compress-streams=y out` |

## Secrets
Passwords never enter `argv`/logs. Encrypt: full argv written to a temp
`@argfile` (`@path` is the only argv entry). Decrypt: temp `--password-file`.
Both deleted after the run; stderr/stdout redacted before returning.

## Discovery
Configured path → beside our exe → `PATH` → `C:\Program Files\qpdf*\bin\qpdf.exe`.
Minimum supported: **11.7.0** (page `--file/--range` syntax, new encrypt form).

## Info JSON (`--json`)
Top-level `pages[]` (count = len), `encrypt.capabilities{...}`.
PDF version/linearized: parse `--check` text ("PDF Version: x.y", "File is (not) linearized").
