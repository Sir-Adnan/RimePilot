# Inspect the built binary and scripts without installing or launching anything.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$binary = Join-Path $root 'target\release\RimePilot.exe'
$content = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($binary))
$levels = [regex]::Matches($content, '<requestedExecutionLevel[^>]+>')
if ($levels.Count -ne 1 -or $levels[0].Value -notmatch 'level="asInvoker"' -or $levels[0].Value -notmatch 'uiAccess="false"') {
    throw 'Expected one asInvoker manifest with uiAccess disabled.'
}
foreach ($file in Get-ChildItem -LiteralPath (Join-Path $root 'tools') -Filter '*.ps1') {
    $tokens = $null
    $errors = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$tokens, [ref]$errors)
    if ($errors.Count) { throw $errors[0] }
    if ($file.Name -like 'install-*') {
        $source = Get-Content -LiteralPath $file.FullName -Raw
        if ($source -notmatch '-RunLevel Limited' -or $source -match 'Highest|--hardware') {
            throw "Unexpected task privilege in $($file.Name)"
        }
    }
}
Write-Output 'RimePilot runs as the caller. Both startup tasks have limited rights.'
