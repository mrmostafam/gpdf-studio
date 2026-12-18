# GPDF Studio RPM. Built by scripts/package-linux.sh on Ubuntu (rpmbuild
# with hand-declared Requires, so no Ubuntu library names leak in).
Name:           gpdf-studio
Version:        @VERSION@
Release:        1%{?dist}
Summary:        Fast, offline desktop app for everyday PDF work (bundled QPDF + Pdfium)
License:        MIT
BuildArch:      x86_64
AutoReqProv:    no
Requires:       glibc, libwayland-client, libxkbcommon, fontconfig, openssl-libs, zlib, libstdc++

%description
Merge, split, edit pages, protect, optimize, and inspect PDFs.
Runs fully offline: the QPDF engine and Pdfium are bundled in
/usr/lib/gpdf-studio, so nothing else needs to be installed first
(beyond the standard desktop libraries declared in Requires).

%install
mkdir -p %{buildroot}
cp -a @STAGE@/* %{buildroot}/

%files
/usr/bin/gpdf-studio
/usr/lib/gpdf-studio/
%{_datadir}/applications/gpdf-studio.desktop
%{_datadir}/pixmaps/gpdf-studio.svg
%{_datadir}/doc/gpdf-studio/QPDF-LICENSE.txt
