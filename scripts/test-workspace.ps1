#Requires -Version 7.2
$ErrorActionPreference = 'Stop'
Push-Location (Resolve-Path "$PSScriptRoot/..")
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo workspace metadata unavailable' }
    $bins = @($metadata.packages.targets | Where-Object { 'bin' -in $_.kind })
    if ($bins.Count -ne 1 -or $bins[0].name -cne 'RimePilot') { throw 'Expected one native RimePilot executable' }
    $versions = @($metadata.packages.version | Sort-Object -Unique)
    if ($versions.Count -ne 1) { throw 'Workspace versions differ' }
    $tree = cargo tree --workspace --locked --prefix none
    if ($LASTEXITCODE -or ($tree -match '^webview2') -or !($tree -match '^slint v')) { throw 'Unexpected desktop dependencies' }
    $notes = "docs/releases/v$($versions[0]).md"
    $docs = Get-Item README.md,CHANGELOG.md,docs/*.md,assets/fonts/README.md,$notes
    foreach ($page in 'README.md','docs/installation.md',$notes) {
        $text = Get-Content -Raw -LiteralPath $page
        foreach ($type in 'msi','zip') {
            $asset = "https://github.com/Sir-Adnan/RimePilot/releases/download/v$($versions[0])/RimePilot-$($versions[0])-x64.$type"
            if (!$text.Contains($asset)) { throw "Missing $type link for $versions in $page" }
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
