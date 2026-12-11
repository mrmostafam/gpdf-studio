# Build release binary and stage a distributable folder (+ optional zip).
# Usage: .\scripts\package-windows.ps1 [-WithQpdf] [-NoZip]
param([switch]$WithQpdf, [switch]$NoZip)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$vcvars = 'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat'
Write-Host 'Building release...'
cmd /c "`"$vcvars`" >nul 2>&1 && cargo build --release"
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$stage = Join-Path $root "dist\gpdf-studio"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item "target\release\gpdf-studio.exe" $stage

if ($WithQpdf) {
    $qpdf = Get-Command qpdf -ErrorAction Stop
    Write-Host "Bundling QPDF from $($qpdf.Source)"
    Copy-Item $qpdf.Source $stage
    Get-ChildItem (Split-Path $qpdf.Source -Parent) -Filter *.dll | Copy-Item -Destination $stage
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
