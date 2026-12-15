#Requires -Version 7.2
# Extract the MSI into an isolated folder. Do not register an installed app.
$ErrorActionPreference='Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$work = "$root\target\verify-$([guid]::NewGuid().ToString('N'))"
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches.Groups[1].Value
$stem = "RimePilot-$version-x64"
New-Item -ItemType Directory -Path $work | Out-Null
$hashes = Get-Content "$root\dist\SHA256SUMS.txt"
foreach ($ext in 'msi','zip') {
    $file = "$stem.$ext"
    if ("$((Get-FileHash "$root\dist\$file").Hash)  $file" -notin $hashes) { throw "Invalid digest for $file" }
}
Expand-Archive "$root\dist\$stem.zip" "$work\zip"
$argsMsi = "/a `"$root\dist\$stem.msi`" /qn TARGETDIR=`"$work\image`" /l*v `"$work\extract.log`""
$proc = Start-Process msiexec.exe -ArgumentList $argsMsi -Wait -PassThru -WindowStyle Hidden
if ($proc.ExitCode) { throw "Administrative extraction failed. Inspect $work\extract.log" }
$expected = 'RimePilot.exe','LICENSE.txt','Icons.txt','ThirdParty.txt','StartHere.txt','ChakraPetch-OFL.txt','Ario-OFL.txt','PredatorKey.ps1'
$portable = @(Get-ChildItem "$work\zip" -Recurse -File -Force)
$installed = @(Get-ChildItem "$work\image" -Recurse -File -Force | Where-Object Name -ne "$stem.msi")
if ((Compare-Object $expected $portable.Name) -or (Compare-Object $expected $installed.Name)) {
    throw 'Unexpected release payload. Review the MSI and portable file lists.'
}
foreach ($name in $expected) {
    $files = @(Get-ChildItem "$work\image" -Recurse -Filter $name)
    if ($files.Count -ne 1 -or (Get-FileHash $files[0].FullName).Hash -ne (Get-FileHash "$work\zip\$name").Hash) { throw "Mismatch in $name" }
}
if ((Get-Item "$work\zip\RimePilot.exe").VersionInfo.ProductVersion -ne $version) { throw 'Incorrect version' }
Write-Output "Verified both $version packages, all eight payload files and version metadata."
