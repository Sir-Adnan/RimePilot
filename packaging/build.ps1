#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'native',
    [switch]$Candidate,
    [string]$CertificateThumbprint,
    [uri]$TimestampUrl
)
$ErrorActionPreference='Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$work = "$root\target\package-$([guid]::NewGuid().ToString('N'))"
$dist = if ($Candidate) { "$root\target\$BuildFolder\packages" } else { "$root\dist" }
$source = "$root\target\$BuildFolder\release"
$buildDir = if ($env:CARGO_BUILD_BUILD_DIR) { "$env:CARGO_BUILD_BUILD_DIR\release" } else { $source }
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches.Groups[1].Value
$stem = "RimePilot-$version-x64"
if (!$version -or (Get-Item "$source\RimePilot.exe").VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the matching native release first.' }
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -ne "v$version") { throw 'Tag/version mismatch' }

function Set-ReleaseSignature([string]$File) {
    if (!$CertificateThumbprint) { return }
    if ($CertificateThumbprint -notmatch '^[a-fA-F0-9]{40}$' -or $TimestampUrl.Scheme -ne 'https') { throw 'Set the signing certificate thumbprint and HTTPS timestamp URL.' }
    signtool.exe sign /sha1 $CertificateThumbprint /tr $TimestampUrl.AbsoluteUri /td sha256 /fd sha256 $File
    if ($LASTEXITCODE -or (Get-AuthenticodeSignature $File).Status -ne 'Valid') { throw 'Signature verification failed' }
}

$wix = "$root\target\wix314"
if (!(Test-Path "$wix\candle.exe")) {
    $archive = "$root\target\wix314-binaries.zip"
    Invoke-WebRequest 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip' -OutFile $archive
    if ((Get-FileHash $archive).Hash -ne '6AC824E1642D6F7277D0ED7EA09411A508F6116BA6FAE0AA5F2C7DAA2FF43D31') { throw 'WiX digest mismatch' }
    Expand-Archive -LiteralPath $archive -DestinationPath $wix
}

New-Item -ItemType Directory -Force -Path "$work\payload",$dist | Out-Null
Push-Location $work
try {
    Copy-Item "$source\RimePilot.exe" payload\RimePilot.exe
    Set-ReleaseSignature "$work\payload\RimePilot.exe"
    if ((Get-Item "$source\RimePilotService.exe").VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the matching service first.' }
    Copy-Item "$source\RimePilotService.exe" RimePilotService.exe
    Set-ReleaseSignature "$work\RimePilotService.exe"
    Copy-Item -LiteralPath "$source\ChakraPetch-OFL.txt","$source\Ario-OFL.txt","$PSScriptRoot\StartHere.txt","$PSScriptRoot\PredatorKey.ps1" -Destination payload
    Copy-Item "$root\LICENSE" payload\LICENSE.txt
    Copy-Item "$root\assets\icons\LICENSE.txt" payload\Icons.txt
    $ico = Get-ChildItem "$buildDir\build" -Recurse -Filter RimePilot.ico | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    Copy-Item -LiteralPath $ico.FullName -Destination RimePilot.ico
    & "$PSScriptRoot\artwork.ps1"
    $license = (Get-Content payload\LICENSE.txt) -join "\par "
    Set-Content -Encoding ascii license.rtf "{\rtf1\ansi\fs19 $license}"
    $packages = cargo metadata --manifest-path "$root\Cargo.toml" --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json -AsHashtable
    if ($LASTEXITCODE) {throw 'Cannot gather license notices'}
    $skia = Get-ChildItem "$buildDir\build" -Recurse -Filter LICENSE_SKIA | Select-Object -First 1
    if (!$skia) {throw 'Missing Skia license'}
    $notices = [Text.StringBuilder]::new()
    $null = $notices.AppendLine('Skia').AppendLine([IO.File]::ReadAllText($skia.FullName))
    foreach ($pkg in $packages.packages) {
        if (!$pkg.source) { continue }
        $null = $notices.AppendLine("`n=== $($pkg.name) $($pkg.version) | $($pkg.license) ===").AppendLine("https://crates.io/crates/$($pkg.name)/$($pkg.version)")
        $folder = Split-Path $pkg.manifest_path
        $files = Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(license|copying|notice|copyright)([-_.]|$)'
        if (Test-Path "$folder\LICENSES") { $files = @($files) + @(Get-ChildItem "$folder\LICENSES" -File -Filter '*Royalty-free*') }
        foreach ($file in $files) { $null = $notices.AppendLine([IO.File]::ReadAllText($file.FullName)) }
    }
    [IO.File]::WriteAllText("$work\payload\ThirdParty.txt",$notices.ToString())
    & "$wix\candle.exe" -nologo -arch x64 "-dVersion=$version" "$PSScriptRoot\RimePilot.wxs"
    if ($LASTEXITCODE) { throw 'WiX compile failed' }
    & "$wix\light.exe" -nologo -ext WixUIExtension -cultures:en-us -loc "$PSScriptRoot\setup.wxl" -sval -spdb -out "$stem.msi" RimePilot.wixobj
    if ($LASTEXITCODE) { throw 'WiX link failed' }
    Set-ReleaseSignature "$work\$stem.msi"
    Set-Content -Encoding ascii payload\RimePilot.portable 'RimePilot Portable'
    Compress-Archive -Path payload\* -DestinationPath "$stem.zip"
    $names = "$stem.msi","$stem.zip"
    $names | ForEach-Object { "$((Get-FileHash $_).Hash.ToLowerInvariant())  $_" } | Set-Content -Encoding ascii SHA256SUMS.txt
    Copy-Item -Path $names -Destination $dist -Force
    Copy-Item SHA256SUMS.txt $dist -Force
    Get-Content SHA256SUMS.txt
} finally {
    Pop-Location
}
