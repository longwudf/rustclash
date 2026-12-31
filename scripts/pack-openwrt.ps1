param(
    [switch]$SkipBuild,
    [string]$Target = "aarch64-unknown-linux-musl",
    [string]$OpenWrtArch = "aarch64_generic",
    [string]$Version = "1.1.0",
    [string]$Release = "1"
)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root "target" }
$Bin = Join-Path $TargetDir "$Target\release\rustclash"

if (-not $SkipBuild) {
    Push-Location $Root
    cargo build --locked --release --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    Pop-Location
}

if (-not (Test-Path $Bin)) { throw "Missing compiled binary: $Bin" }
node --check "$Root\assets\app.js"
if ($LASTEXITCODE -ne 0) { throw "app.js syntax check failed" }

node "$Root\scripts\build-ipk.cjs" $Bin $OpenWrtArch $Version $Release
if ($LASTEXITCODE -ne 0) { throw "build-ipk.cjs failed" }
