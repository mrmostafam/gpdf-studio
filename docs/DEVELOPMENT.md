# Development

## Prerequisites
- Rust stable (recent; GPUI 0.3.0 needs a current stable — 1.100.x verified)
- **Windows:** Visual Studio 2022 Build Tools with the C++ workload **and** the
  Windows 11 SDK component. Quick install:
  ```
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements --override "--passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (for SDK: run vs_installer modify --add Microsoft.VisualStudio.Component.Windows11SDK.26100)
  ```
- **Linux:** `libwayland-dev libxkbcommon-dev libfontconfig1-dev` (Wayland/X11 features)
- **QPDF ≥ 11.7** on PATH, or configure its path in Settings
  (Windows: `winget install qpdf` · Linux: `apt install qpdf`)

## Build & test (Windows)
Rust needs the MSVC environment, so wrap cargo in `vcvars64.bat`:
```
cmd /c "\"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat\" >nul 2>&1 && cargo build && cargo test"
```
Linux: plain `cargo build && cargo test`.

## Layout
See `ARCHITECTURE.md`. Rules: split files by responsibility on next touch
(the shell and several views exceed ~200 lines today), no `unwrap` in
production paths, secrets never in argv/logs, presentation never builds
QPDF flags.

## Distribution
- **GitHub release** (`.github/workflows/release.yml`, on `v*` tags): builds
  everything on GitHub Actions and attaches all three installers to the
  release — Windows setup, Ubuntu `.deb`, Fedora `.rpm`. In CI, QPDF is
  downloaded from the official qpdf GitHub release (latest version,
  SHA-256-verified against the published `.sha256` manifest) for both
  platforms; the Windows job normalizes the VC++ runtime next to it.
- **Installer** (`scripts/build-installer.ps1`): self-contained setup embedding
  the app, QPDF, Pdfium, and the VC++ runtime (payload staged into
  `installer/payload/`; the Pdfium download is SHA-256-pinned and verified).
  `-Sign -CertThumbprint <t>` code-signs the setup exe.
- **Linux packages** (`scripts/package-linux.sh <qpdf> <qpdf-lib-dir> <libpdfium.so>`):
  stages `/usr/lib/gpdf-studio` (app + bundled `qpdf` + the whole QPDF zip
  `lib/` dir + `libpdfium`, `$ORIGIN` rpath via patchelf), then builds the
  `.deb` (dpkg-deb) and the `.rpm` (rpmbuild, hand-declared `Requires`,
  `AutoReqProv: no`).
- **Portable zip** (`scripts/package-windows.ps1 [-WithQpdf]`): the app plus
  `pdfium.dll` always; QPDF and its DLLs only with `-WithQpdf`.

Both scripts locate Visual Studio via `vswhere`. Without a bundled copy, the
QPDF locator checks, in order: user-configured path → file beside our exe →
PATH → `C:\Program Files\qpdf*\bin`. QPDF is Apache-2.0; its license is
included in both packages.
