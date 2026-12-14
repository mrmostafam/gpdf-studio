# Build the modern GPDF Studio installer with bundled QPDF.
# Usage: .\scripts\build-installer.ps1 [-SkipAppBuild] [-Sign -CertThumbprint <thumbprint>]
# Output: dist\GPDF-Studio-Setup-<version>-win64.exe
param([switch]$SkipAppBuild, [switch]$Sign, [string]$CertThumbprint)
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
function Invoke-Cargo([string]$CargoArgs) {
    # 'Stop' would turn cargo's stderr progress lines into terminating errors.
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    cmd /c "`"$vcvars`" >nul 2>&1 && cargo $CargoArgs"
    $code = $LASTEXITCODE
    $ErrorActionPreference = $prev
    if ($code -ne 0) { throw "cargo $CargoArgs failed ($code)" }
}

if (-not $SkipAppBuild) {
    Write-Host 'Building release app...'
    Invoke-Cargo 'build --release'
}

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# --- Stage the payload that gpdf-setup embeds via include_bytes! ---
$payload = Join-Path $root 'installer\payload'
New-Item -ItemType Directory -Force $payload | Out-Null
Write-Host "Staging payload into $payload"

$appExe = Join-Path $root 'target\release\gpdf-studio.exe'
if (-not (Test-Path $appExe)) { throw "App not built: $appExe (run without -SkipAppBuild)" }
Copy-Item $appExe $payload -Force

$qpdfBin = $null
$qpdfCmd = Get-Command qpdf -ErrorAction SilentlyContinue
if ($qpdfCmd) {
    $qpdfBin = Split-Path $qpdfCmd.Source -Parent
} else {
    $newest = Get-ChildItem 'C:\Program Files\qpdf*' -Directory -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($newest) { $qpdfBin = Join-Path $newest.FullName 'bin' }
}
if (-not $qpdfBin -or -not (Test-Path (Join-Path $qpdfBin 'qpdf.exe'))) {
    throw 'QPDF not found on PATH or under C:\Program Files\qpdf*. Install it first: winget install qpdf'
}
Write-Host "Bundling QPDF from $qpdfBin"

# Keep in sync with PAYLOAD in src/bin/gpdf-setup.rs and SETUP_PAYLOAD in build.rs.
$payloadFiles = @(
    'qpdf.exe', 'qpdf30.dll',
    'concrt140.dll', 'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll',
    'msvcp140_atomic_wait.dll', 'msvcp140_codecvt_ids.dll',
    'vcruntime140.dll', 'vcruntime140_1.dll'
)
foreach ($f in $payloadFiles) {
    $src = Join-Path $qpdfBin $f
    if (-not (Test-Path $src)) { throw "QPDF payload file missing: $src" }
    Copy-Item $src $payload -Force
}

# Pdfium (render/extract tools): staged next to the app at install time.
$pdfiumDll = Join-Path $payload 'pdfium.dll'
if (-not (Test-Path $pdfiumDll) -or (Get-Item $pdfiumDll).Length -eq 0) {
    Write-Host 'Downloading Pdfium 8179 (win-x64)...'
    $tgz = Join-Path $env:TEMP 'gpdf-pdfium-win-x64.tgz'
    Invoke-WebRequest -Uri 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8179/pdfium-win-x64.tgz' -OutFile $tgz
    # Pin the archive hash: a native DLL from the network is shipped to every
    # user, so a substituted download must fail the build loudly.
    $expectedPdfiumHash = '836A77C9053F624839C66010CDDEA7B675628A36B8831D2330178BB169D241B6'
    $actualPdfiumHash = (Get-FileHash $tgz -Algorithm SHA256).Hash
    if ($actualPdfiumHash -ne $expectedPdfiumHash) {
        throw "Pdfium archive hash mismatch: got $actualPdfiumHash, expected $expectedPdfiumHash"
    }
    $tmp = Join-Path $env:TEMP 'gpdf-pdfium-out'
    New-Item -ItemType Directory -Force $tmp | Out-Null
    tar -xzf $tgz -C $tmp bin/pdfium.dll
    Copy-Item (Join-Path $tmp 'bin\pdfium.dll') $payload -Force
}

$qver = (& qpdf --version 2>$null | Select-Object -First 1)
if (-not $qver) { $qver = 'QPDF (bundled)' }
@"
$qver

QPDF is included under the Apache License 2.0.
Copyright (C) 2000-2026 Jay Berkenbilt and contributors.
See https://qpdf.readthedocs.io for license details.
"@ | Set-Content (Join-Path $payload 'QPDF-LICENSE.txt')

# Fail loudly instead of shipping a setup with an empty/stale payload.
foreach ($f in @('gpdf-studio.exe', 'pdfium.dll') + $payloadFiles + @('QPDF-LICENSE.txt')) {
    $info = Get-Item (Join-Path $payload $f)
    if ($info.Length -eq 0) { throw "Staged payload file is empty: $f" }
}
if ((Get-Item (Join-Path $payload 'gpdf-studio.exe')).Length -ne (Get-Item $appExe).Length) {
    throw 'Staged gpdf-studio.exe does not match the freshly built app'
}

# --- Build the setup binary (embeds the payload) ---
Write-Host 'Building installer (gpdf-setup)...'
Invoke-Cargo 'build --release --bin gpdf-setup'

$setupExe = Join-Path $root 'target\release\gpdf-setup.exe'
$setupSize = (Get-Item $setupExe).Length
if ($setupSize -lt 15MB) {
    throw "Setup binary suspiciously small ($setupSize bytes) - payload may not have been embedded. Delete target\release\gpdf-setup.exe and rebuild."
}

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$out = Join-Path $dist "GPDF-Studio-Setup-$version-win64.exe"
Copy-Item $setupExe $out -Force

# Optional code signing (needs a code-signing cert in the machine store).
# Unsigned installers trigger SmartScreen warnings for end users.
if ($Sign) {
    if (-not $CertThumbprint) { throw '-Sign requires -CertThumbprint <thumbprint>' }
    $signtool = Get-ChildItem (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin\*\x64\signtool.exe') -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $signtool) { throw 'signtool.exe not found under Windows Kits\10\bin (install the Windows SDK).' }
    & $signtool.FullName sign /sha1 $CertThumbprint /fd SHA256 $out
    if ($LASTEXITCODE -ne 0) { throw "signtool failed ($LASTEXITCODE)" }
    Write-Host 'Signed setup.'
}
Write-Host "Wrote $out ($([math]::Round($setupSize / 1MB, 1)) MB, includes $qver)"
