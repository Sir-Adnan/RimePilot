# Isolated from the main app's static CRT settings and lockfile.
[CmdletBinding()]
param([switch]$Test, [switch]$Lint, [switch]$Desktop, [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'slint')
$ErrorActionPreference = 'Stop'
$oldFlags = $env:RUSTFLAGS
$oldTarget = $env:CARGO_TARGET_DIR
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
Push-Location $PSScriptRoot
try {
    $env:CARGO_TARGET_DIR = "$root\target\$BuildFolder"
    $env:RUSTFLAGS = '-C target-feature=-crt-static'
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Slint build failed' }
    Copy-Item -LiteralPath 'ui/fonts/OFL.txt' -Destination "$env:CARGO_TARGET_DIR\release\ChakraPetch-OFL.txt" -Force
    Copy-Item -LiteralPath 'ui/fonts/Ario-OFL.txt' -Destination "$env:CARGO_TARGET_DIR\release" -Force
    if ($Test) {
        $binary = [IO.File]::ReadAllBytes("$env:CARGO_TARGET_DIR\release\rimepilot-slint.exe")
        $image = [Text.Encoding]::Latin1.GetString($binary)
        foreach ($typeface in 'ChakraPetch-Regular','ChakraPetch-SemiBold','Ario-Dots1') {
            $font = [IO.File]::ReadAllBytes("$PSScriptRoot\ui\fonts\$typeface.ttf")
            if (!$image.Contains([Text.Encoding]::Latin1.GetString($font))) {
                throw "Missing embedded font $typeface"
            }
        }
        $image = $null
        $levels = [regex]::Matches([Text.Encoding]::ASCII.GetString($binary), '<requestedExecutionLevel[^>]+>')
        if ($levels.Count -ne 1 -or $levels[0].Value -notmatch "level='asInvoker'" -or $levels[0].Value -notmatch "uiAccess='false'") {
            throw 'Expected one asInvoker manifest without UI access.'
        }
        $tree = cargo tree --locked --prefix none
        if ($LASTEXITCODE -or ($tree -match '^webview2')) { throw 'Check native dependencies' }
        Write-Output 'Native asInvoker manifest and dependency checks passed.'
        cargo test --locked
        if ($LASTEXITCODE) { throw 'Slint tests failed' }
        & "$PSScriptRoot/test-bench.ps1"
    }
    if ($Desktop) {
        cargo test --locked -- --ignored --test-threads=1
        if ($LASTEXITCODE) { throw 'Dashboard input checks failed' }
        & "$PSScriptRoot/test-tray.ps1" -BuildFolder $BuildFolder
        & "$PSScriptRoot/test-window.ps1" -BuildFolder $BuildFolder
    }
    if ($Lint) {
        cargo fmt --check
        if ($LASTEXITCODE) { throw 'Formatting check failed' }
        cargo clippy --locked --profile test --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw 'Clippy failed' }
    }
} finally {
    Pop-Location
    $env:RUSTFLAGS = $oldFlags
    $env:CARGO_TARGET_DIR = $oldTarget
}
