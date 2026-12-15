#Requires -Version 7.2
# Read-only. No install action, StartService call or hardware command.
param([ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder='native')
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$folder=Join-Path $root "target/$BuildFolder/release"
$plan=& "$root/packaging/ControlService.ps1" -Action Plan -BuildFolder $BuildFolder
if ($plan.Startup -ne 'Manual' -or $plan.UserRights -ne 0x15 -or
    $plan.RequiredPrivileges -cne 'SeChangeNotifyPrivilege/SeImpersonatePrivilege' -or
    $plan.Destination -ne (Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'RimePilot') -or
    $plan.AppHash -ne (Get-FileHash -LiteralPath "$folder/RimePilot.exe").Hash -or
    $plan.ServiceHash -ne (Get-FileHash -LiteralPath "$folder/RimePilotService.exe").Hash) {
    throw 'Unexpected service deployment plan.'
}
foreach ($arguments in '','--hardware 1','--owner S-1-5-18') {
    $info=[Diagnostics.ProcessStartInfo]::new("$folder/RimePilotService.exe",$arguments)
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $child=[Diagnostics.Process]::Start($info)
    try {
        if (!$child.WaitForExit(6000) -or $child.ExitCode -ne 1) {throw 'Expected service to reject a direct launch.'}
    } finally { $child.Dispose() }
}
$legacy = Start-Process -FilePath "$folder/RimePilot.exe" -ArgumentList '--hardware 1' -WindowStyle Hidden -PassThru -Wait
if ($legacy.ExitCode -ne 1) {throw 'The retired writable helper role must be rejected.'}
'Manual service plan verified. Direct launches and the retired control role rejected.'
