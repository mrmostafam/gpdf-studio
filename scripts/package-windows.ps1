# Build release binary and stage a distributable folder (+ optional zip).
# Usage: .\scripts\package-windows.ps1 [-WithQpdf] [-NoZip]
param([switch]$WithQpdf, [switch]$NoZip)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

# Locate VS via vswhere (any install with the C++ tools), not a hardcoded path.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vsInstall = if (Test-Path $vswhere) {
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
} else { $null }
$vcvars = if ($vsInstall) {
    Join-Path $vsInstall 'VC\Auxiliary\Build\vcvars64.bat'
} else {
    'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
}
if (-not (Test-Path $vcvars)) {
    throw "vcvars64.bat not found: $vcvars. Install VS 2022 Build Tools with the C++ workload (see docs/DEVELOPMENT.md)."
}
Write-Host 'Building release...'
cmd /c "`"$vcvars`" >nul 2>&1 && cargo build --release"
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$stage = Join-Path $root "dist\gpdf-studio"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\release\gpdf-studio.exe" $stage

# Pdfium ships beside the app (the installer embeds it; the zip must too,
# otherwise Render & Extract is broken in portable builds). Reuse the
# hash-verified staged copy when present, else download with the same pin
# build-installer.ps1 uses.
$pdfiumStaged = Join-Path $root 'installer\payload\pdfium.dll'
if ((Test-Path $pdfiumStaged) -and (Get-Item $pdfiumStaged).Length -gt 0) {
    Copy-Item $pdfiumStaged $stage
} else {
    $tgz = Join-Path $env:TEMP 'gpdf-pdfium-win-x64.tgz'
    Invoke-WebRequest -Uri 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8179/pdfium-win-x64.tgz' -OutFile $tgz
    $expectedPdfiumHash = '836A77C9053F624839C66010CDDEA7B675628A36B8831D2330178BB169D241B6'
    $actualPdfiumHash = (Get-FileHash $tgz -Algorithm SHA256).Hash
    if ($actualPdfiumHash -ne $expectedPdfiumHash) {
        throw "Pdfium archive hash mismatch: got $actualPdfiumHash, expected $expectedPdfiumHash"
    }
    $tmp = Join-Path $env:TEMP 'gpdf-pdfium-out'
    New-Item -ItemType Directory -Force $tmp | Out-Null
    tar -xzf $tgz -C $tmp bin/pdfium.dll
    Copy-Item (Join-Path $tmp 'bin\pdfium.dll') $stage
}

if ($WithQpdf) {
    $qpdf = Get-Command qpdf -ErrorAction Stop
    Write-Host "Bundling QPDF from $($qpdf.Source)"
    Copy-Item $qpdf.Source $stage
    # Explicit list (mirrors $payloadFiles in build-installer.ps1): copying
    # every *.dll would drag unrelated MSYS2/Conda DLLs into the zip.
    $qpdfDlls = @(
        'qpdf30.dll',
        'concrt140.dll', 'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll',
        'msvcp140_atomic_wait.dll', 'msvcp140_codecvt_ids.dll',
        'vcruntime140.dll', 'vcruntime140_1.dll'
    )
    foreach ($f in $qpdfDlls) {
        $src = Join-Path (Split-Path $qpdf.Source -Parent) $f
        if (-not (Test-Path $src)) { throw "QPDF runtime file missing: $src" }
        Copy-Item $src $stage
    }
    @"
GPDF Studio $version (with bundled QPDF)

QPDF is included under the Apache License 2.0.
Copyright (C) 2000-2026 Jay Berkenbilt and contributors.
See https://qpdf.readthedocs.io for license details.
"@ | Set-Content (Join-Path $stage 'QPDF-LICENSE.txt')
} else {
    @"
GPDF Studio $version

Requires QPDF >= 11.7 on PATH (or set its path in Settings).
Windows: winget install qpdf
"@ | Set-Content (Join-Path $stage 'README.txt')
}

if (-not $NoZip) {
    $zip = Join-Path $root "dist\gpdf-studio-$version-win64.zip"
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path $stage -DestinationPath $zip
    Write-Host "Wrote $zip"
}
Write-Host "Staged: $stage"
