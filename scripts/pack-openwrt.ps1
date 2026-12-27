param(
    [switch]$SkipBuild,
    [string]$Target = "aarch64-unknown-linux-musl",
    [string]$OpenWrtArch = "aarch64_generic",
    [string]$Version = "1.0.4",
    [string]$Release = "1"
)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Bin = Join-Path $Root "target\$Target\release\rustclash"

if (-not $SkipBuild) {
    Push-Location $Root
    cargo build --release --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    Pop-Location
}

if (-not (Test-Path $Bin)) { throw "Missing compiled binary: $Bin" }
node --check "$Root\assets\app.js"
if ($LASTEXITCODE -ne 0) { throw "app.js syntax check failed" }
node "$Root\scripts\ui-test.cjs"
if ($LASTEXITCODE -ne 0) { throw "ui-test.cjs failed" }

node "$Root\scripts\build-ipk.cjs" $Bin $OpenWrtArch $Version $Release
if ($LASTEXITCODE -ne 0) { throw "build-ipk.cjs failed" }
