# Build the release binary and assemble the distribution folder:
#   dist/quran-player.exe + dist/libmpv-2.dll
# Usage: powershell -ExecutionPolicy Bypass -File scripts/make-dist.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Error "cargo build --release failed"
    exit $LASTEXITCODE
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item (Join-Path $root "target\release\quran-player.exe") $dist -Force
Copy-Item (Join-Path $root "libmpv-2.dll") $dist -Force
Write-Host "Done: $dist\quran-player.exe and $dist\libmpv-2.dll"
