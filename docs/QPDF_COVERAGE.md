# QPDF Feature Coverage

Audited against QPDF 12.4.1 (github.com/qpdf/qpdf, `qpdf --help` topics).
QPDF is a libqpdf CLI transformer: it does **not** render pages or extract text.

Legend: ✅ in app · 🟡 partial · 🔴 missing · ⛔ excluded on purpose

| QPDF capability | Key flags | GPDF status |
|---|---|---|
| Merge pages | `--empty --pages --file` | ✅ |
| Split pages | `--split-pages` | ✅ |
| Extract pages (new PDF from pages) | `--pages --range` | ✅ Extract tool |
| Reorder/duplicate/delete pages | `--pages --range` | ✅ Organize |
| Rotate | `--rotate` | ✅ |
| Encrypt AES-256 + permissions | `--encrypt --bits=256` | ✅ incl. accessibility/assemble/modify-other/cleartext |
| Decrypt | `--decrypt` | ✅ |
| Remove restrictions (signed files) | `--remove-restrictions` | ✅ Decrypt toggle |
| Copy encryption from a file | `--copy-encryption` | ✅ Encrypt view toggle |
| Linearize / object streams / compress | `--linearize --object-streams --compress-streams` | ✅ |
| Recompress flate + level | `--recompress-flate --compression-level` | ✅ Optimize |
| Image optimization (size-guarded JPEG) | `--optimize-images --jpeg-quality` | ✅ Optimize |
| Attachments add/list/extract | `--add-attachment --list-attachments --show-attachment` | ✅ Attachments tool |
| Copy attachments from another file | `--copy-attachments-from` | ✅ Attachments tool |
| Overlay / underlay | `--overlay/--underlay --file --from --to --repeat` | ✅ Overlay tool |
| Info (pages/version/encryption/linearized) | `--json --check` | ✅ + permissions summary |
| Validate | `--check` (+`--check-linearization` via check text) | ✅ |
| Deep inspection | `--show-object/--show-pages/--show-xref/--raw-stream-data` | ✅ Deep Inspect tool |
| QDF mode (inspect structure as text) | `--qdf` | ✅ Deep Inspect (export + preview) |
| JSON metadata edit | `--json-input --update-from-json` | ✅ Metadata & Labels tool (two-step engine run, live-verified) |
| Page labels editing | `--set-page-labels` / JSON | ✅ Metadata & Labels tool |
| Replace input in place | `--replace-input` | ⛔ refused (safety: outputs always separate) |
| Weak crypto (40-bit / RC4) | `--allow-weak-crypto` | ⛔ refused |
| Forensic password modes | `--password-is-hex-key` etc. | ⛔ out of scope |

All ✅ rows verified live against QPDF 12.4.1 during development.
