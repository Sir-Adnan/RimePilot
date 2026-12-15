#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Push-Location (Resolve-Path "$PSScriptRoot/..")
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo workspace metadata unavailable' }
    $bins = @($metadata.packages.targets | Where-Object { 'bin' -in $_.kind })
    if (($bins.name | Sort-Object) -join ',' -cne 'RimePilot,RimePilotService') { throw 'Expected dashboard and service executables' }
    $serviceTree = cargo tree --locked -p rimepilot-service --prefix none --edges normal,build
    if ($LASTEXITCODE -or ($serviceTree -match '^(slint|i-slint-|winit |skia-|femtovg |glow |rimepilot(-control|-gaming|-monitoring)? v)')) {
        throw 'Service must build independently of dashboard, hotkeys and game tracking'
    }
    $versions = @($metadata.packages.version | Sort-Object -Unique)
    if ($versions.Count -ne 1) { throw 'Workspace versions differ' }
    $tree = cargo tree --workspace --locked --prefix none
    if ($LASTEXITCODE -or ($tree -match '^webview2') -or !($tree -match '^slint v')) { throw 'Unexpected desktop dependencies' }
    $controlTree = cargo tree --locked -p rimepilot-control --prefix none --edges normal,build
    if ($LASTEXITCODE -or ($controlTree -match '^(slint|i-slint-|winit |skia-|femtovg |glow |rimepilot v)')) {
        throw 'Control must build independently of the dashboard and graphics stack'
    }
    # During candidate testing public downloads must still point to the
    # released binaries. A tagged release must have its own public links.
    $current = $versions[0]
    $candidateNotes = "docs/releases/v$current.md"
    $published = $current
    if ((Get-Content -Raw -LiteralPath $candidateNotes).Contains('**Local candidate**')) {
        if ($env:GITHUB_REF_TYPE -eq 'tag') {throw 'Finalize candidate notes before tagging.'}
        $published = (Select-String -LiteralPath README.md -Pattern '/releases/tag/v(\d+\.\d+\.\d+)\)' | Select-Object -First 1).Matches.Groups[1].Value
        if (!$published -or [version]$published -ge [version]$current) {throw 'Expected an earlier public release.'}
        foreach ($type in 'msi','zip') {
            if (!(Get-Content -Raw -LiteralPath $candidateNotes).Contains("RimePilot-$current-x64.$type")) {
                throw "Missing candidate $type filename."
            }
        }
    }
    $notes = "docs/releases/v$published.md"
    $docs = Get-Item README.md,CHANGELOG.md,docs/*.md,assets/fonts/README.md,$notes
    if ($current -ne $published) { $docs += Get-Item -LiteralPath $candidateNotes }
    foreach ($page in 'README.md','docs/installation.md',$notes) {
        $text = Get-Content -Raw -LiteralPath $page
        foreach ($type in 'msi','zip') {
            $asset = "https://github.com/Sir-Adnan/RimePilot/releases/download/v$published/RimePilot-$published-x64.$type"
            if (!$text.Contains($asset)) { throw "Missing $type link for $published in $page" }
        }
    }
    $count = 0
    foreach ($doc in $docs) {
        $content = Get-Content -Raw -LiteralPath $doc.FullName
        foreach ($link in [regex]::Matches($content, '\]\(([^)#\s]+)(?:#[^)]*)?\)')) {
            $name = $link.Groups[1].Value
            if ($name -match '^[a-z]+:') { continue }
            $count++
            if (!(Test-Path -LiteralPath (Join-Path $doc.DirectoryName $name))) {
                throw "Broken local link in $($doc.Name) -> $name"
            }
        }
    }
    Write-Output "RimePilot $versions workspace and $count local documentation paths verified."
} finally {
    Pop-Location
}
