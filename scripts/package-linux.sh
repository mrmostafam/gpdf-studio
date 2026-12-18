#!/usr/bin/env bash
# Stage the Linux install tree and build .deb (Ubuntu) + .rpm (Fedora).
# Everything the app needs at runtime (QPDF, Pdfium) is bundled in
# /usr/lib/gpdf-studio next to the binary; the packages only declare the
# standard desktop libraries (Wayland/X11, fontconfig, OpenSSL, zlib).
# Usage: bash scripts/package-linux.sh <qpdf-bin> <qpdf-lib-dir> <libpdfium.so> [outdir]
# <qpdf-lib-dir> is the lib/ dir of the official QPDF linux zip: it holds
# libqpdf plus its bundled deps (gnutls, jpeg, ...), all shipped as-is.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
version="$(grep -m1 '^version' "$root/Cargo.toml" | sed -E 's/.*"([^"]+)".*/\1/')"
qpdf_bin="${1:?qpdf binary required}"
qpdf_libdir="${2:?QPDF lib dir required}"
pdfium_so="${3:?libpdfium.so required}"
[ -f "$qpdf_bin" ] && [ -d "$qpdf_libdir" ] && [ -f "$pdfium_so" ] \
    || { echo "inputs not found: $qpdf_bin / $qpdf_libdir / $pdfium_so" >&2; exit 1; }
out="${4:-$root/dist}"

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
libdir="$stage/usr/lib/gpdf-studio"
mkdir -p "$libdir" "$stage/usr/bin" "$stage/usr/share/applications" \
    "$stage/usr/share/pixmaps" "$stage/usr/share/doc/gpdf-studio"

install -Dm755 "$root/target/release/gpdf-studio" "$libdir/gpdf-studio"
install -Dm755 "$qpdf_bin" "$libdir/qpdf"
# Whole bundled lib dir (libqpdf + gnutls/jpeg/... deps), dereferencing
# SONAME symlinks so every name the loader asks for exists as a real file.
cp -aL "$qpdf_libdir"/*.so* "$libdir/"
install -Dm755 "$pdfium_so" "$libdir/libpdfium.so"
install -Dm644 "$root/packaging/gpdf-studio.desktop" "$stage/usr/share/applications/gpdf-studio.desktop"
cp "$root/assets/logo.svg" "$stage/usr/share/pixmaps/gpdf-studio.svg"
ln -s "../lib/gpdf-studio/gpdf-studio" "$stage/usr/bin/gpdf-studio"

qver="$("$libdir/qpdf" --version 2>/dev/null | head -n1 || echo 'QPDF (bundled)')"
printf '%s\n\nQPDF is included under the Apache License 2.0.\nCopyright (C) 2000-2026 Jay Berkenbilt and contributors.\nSee https://qpdf.readthedocs.io for license details.\n' \
    "$qver" > "$stage/usr/share/doc/gpdf-studio/QPDF-LICENSE.txt"

# Bundled binaries/libs resolve each other from their own directory
# (app -> libpdfium, qpdf -> libqpdf, libqpdf -> its bundled deps).
for f in "$libdir/gpdf-studio" "$libdir/qpdf"; do
    patchelf --set-rpath '$ORIGIN' "$f"
done
find "$libdir" -maxdepth 1 -name '*.so*' -type f \
    -exec patchelf --set-rpath '$ORIGIN' {} +

mkdir -p "$out"

# --- .deb (Ubuntu) ---
mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<EOF
Package: gpdf-studio
Version: $version
Architecture: amd64
Maintainer: GPDF Studio
Depends: libc6 (>= 2.34), libstdc++6, libgcc-s1, libwayland-client0, libwayland-cursor0, libxkbcommon0, libfontconfig1, libssl3, zlib1g, libx11-6, libxcb1
Description: Fast, offline desktop app for everyday PDF work
 Merge, split, edit pages, protect, optimize, and inspect PDFs.
 QPDF and Pdfium are bundled; no separate downloads needed.
EOF
dpkg-deb --build --root-owner-group "$stage" "$out/gpdf-studio_${version}_amd64.deb"
echo "Wrote $out/gpdf-studio_${version}_amd64.deb"

# --- .rpm (Fedora) ---
rm -rf "$stage/DEBIAN"  # deb metadata must not leak into the rpm payload
spec="$(mktemp)"
sed -e "s/@VERSION@/$version/" -e "s|@STAGE@|$stage|" \
    "$root/packaging/gpdf-studio.spec" > "$spec"
top="$(mktemp -d)"
mkdir -p "$top"/BUILD "$top"/RPMS "$top"/SOURCES "$top"/SPECS "$top"/SRPMS
rpmbuild -bb "$spec" --define "_topdir $top" --define "_rpmdir $out" --define "_buildrootdir $top/BUILDROOT"
# rpmbuild drops the binary under an arch subdir of _rpmdir; normalize name.
find "$out" -name 'gpdf-studio-*.rpm' -exec mv {} "$out/gpdf-studio-${version}-1.x86_64.rpm" \;
echo "Wrote $out/gpdf-studio-${version}-1.x86_64.rpm"
