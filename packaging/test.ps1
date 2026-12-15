#Requires -Version 7.2
# Extract the MSI into an isolated folder. Do not register an installed app.
param([ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder='native', [switch]$Candidate)
$ErrorActionPreference='Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$dist = if ($Candidate) { "$root\target\$BuildFolder\packages" } else { "$root\dist" }
$work = "$root\target\verify-$([guid]::NewGuid().ToString('N'))"
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches.Groups[1].Value
$stem = "RimePilot-$version-x64"
New-Item -ItemType Directory -Path $work | Out-Null
$hashes = Get-Content "$dist\SHA256SUMS.txt"
foreach ($ext in 'msi','zip') {
    $file = "$stem.$ext"
    if ("$((Get-FileHash "$dist\$file").Hash)  $file" -notin $hashes) { throw "Invalid digest for $file" }
}
Expand-Archive "$dist\$stem.zip" "$work\zip"
$argsMsi = "/a `"$dist\$stem.msi`" /qn TARGETDIR=`"$work\image`" /l*v `"$work\extract.log`""
$proc = Start-Process msiexec.exe -ArgumentList $argsMsi -Wait -PassThru -WindowStyle Hidden
if ($proc.ExitCode) { throw "Administrative extraction failed. Inspect $work\extract.log" }
$expected = 'RimePilot.exe','LICENSE.txt','Icons.txt','ThirdParty.txt','StartHere.txt','ChakraPetch-OFL.txt','Ario-OFL.txt','PredatorKey.ps1'
$portable = @(Get-ChildItem "$work\zip" -Recurse -File -Force)
$installed = @(Get-ChildItem "$work\image" -Recurse -File -Force | Where-Object Name -ne "$stem.msi")
if ((Compare-Object ($expected + 'RimePilot.portable') $portable.Name) -or (Compare-Object ($expected + 'RimePilotService.exe') $installed.Name)) {
    throw 'Unexpected release payload. Review the MSI and portable file lists.'
}
foreach ($name in $expected) {
    $files = @(Get-ChildItem "$work\image" -Recurse -Filter $name)
    if ($files.Count -ne 1 -or (Get-FileHash $files[0].FullName).Hash -ne (Get-FileHash "$work\zip\$name").Hash) { throw "Mismatch in $name" }
}
if ((Get-Item "$work\zip\RimePilot.exe").VersionInfo.ProductVersion -ne $version) { throw 'Incorrect version' }
# A marker alone never grants control. Direct launches have no approved peer.
if ((Get-Content -Raw -LiteralPath "$work\zip\RimePilot.portable").Trim() -cne 'RimePilot Portable') {
    throw 'Missing portable distribution marker.'
}
foreach ($arguments in '--portable-control 0','--portable-control 1 extra','--portable-control') {
    $child = Start-Process -FilePath "$work\zip\RimePilot.exe" -ArgumentList $arguments -WindowStyle Hidden -PassThru -Wait
    if ($child.ExitCode -ne 1) {throw 'Expected portable controller to refuse a direct launch.'}
}
$svc = $installed | Where-Object Name -eq RimePilotService.exe
if ($svc.VersionInfo.ProductVersion -ne $version) { throw 'Incorrect service version' }
$source = "$root\target\$BuildFolder\release\RimePilotService.exe"
if ($Candidate -and (Get-FileHash "$work\zip\RimePilot.exe").Hash -ne (Get-FileHash "$root\target\$BuildFolder\release\RimePilot.exe").Hash) {
    throw 'Dashboard payload mismatch'
}
if ($Candidate -and (Get-FileHash $svc.FullName).Hash -ne (Get-FileHash $source).Hash) { throw 'Service payload mismatch' }
& "$PSScriptRoot\test-tables.ps1" -File "$dist\$stem.msi"
Write-Output "Verified $version MSI and ZIP, shared files, portable marker and MSI-only service."
