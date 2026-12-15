#Requires -Version 7.2
# Read-only field check. Keep its output local. It never starts the app or changes the Run key.
[CmdletBinding()]
param(
    [ValidateSet('Off','Tray','AutoAC','AutoAlways','LastAC')]
    [string]$Expected='AutoAC',
    [switch]$AfterLogin,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder='native'
)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/bench.ps1"
$root=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) RimePilot
$build=(Resolve-Path "$PSScriptRoot/../target/$BuildFolder/release").Path
foreach ($file in 'RimePilot.exe','RimePilotService.exe') {
    if ((Get-FileHash -LiteralPath "$root\$file").Hash -ne (Get-FileHash -LiteralPath "$build\$file").Hash) {
        throw "$file differs from the selected build."
    }
}
$exe="$root\RimePilot.exe"
$policies=@{Tray='--hidden';AutoAC='--hidden --auto-ac';AutoAlways='--hidden --auto-control';LastAC='--hidden --last-ac'}
$key=Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$registered=$key.GetValue('RimePilot.Slint',$null,[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
$wanted=if ($Expected -ne 'Off') {'"'+$exe+'" '+$policies[$Expected]}
if ($registered -cne $wanted -or ($null -ne $registered -and $key.GetValueKind('RimePilot.Slint') -ne 'String')) {
    throw "RimePilot sign-in registration differs from $Expected."
}
$source=[RimeBench]::Source()
$session=(Get-Process -Id $PID).SessionId
$processes=@(Get-CimInstance Win32_Process -Filter "Name='RimePilot.exe' AND SessionId=$session" -Property ProcessId,ParentProcessId,CommandLine,ExecutablePath,CreationDate)
$hosts=@($processes | Where-Object { $_.ExecutablePath -eq $exe -and $_.ParentProcessId -notin $processes.ProcessId })
$service=Get-CimInstance Win32_Service -Filter "Name='RimePilotControl'" -Property State,ProcessId
if (!$service) {throw 'Expected Full installation.'}
if ($AfterLogin) {
    if ($Expected -eq 'Off') {
        if ($processes.Count -or $service.State -ne 'Stopped') { throw 'Expected no startup activity.' }
    } else {
        if ($hosts.Count -ne 1 -or $processes.Count -ne 1 -or $hosts[0].CommandLine -cne $wanted) {
            throw 'Expected one hidden host with exactly the registered command. Leave the dashboard closed.'
        }
        if ($source -eq 'Unknown' -and $Expected -ne 'Tray') {throw 'Power source unknown. Check the tray.'}
        $running=($Expected -eq 'AutoAlways' -or ($source -eq 'AC' -and $Expected -in 'AutoAC','LastAC'))
        if ($running -ne ($service.State -eq 'Running') -or (!$running -and $service.State -ne 'Stopped')) {
            throw 'Unexpected service state. Check the power source at sign-in, tray status, conflicts and recovery.'
        }
    }
}
[pscustomobject]@{
    CheckedUtc=[DateTime]::UtcNow.ToString('o')
    Policy=$Expected
    AfterLogin=[bool]$AfterLogin
    PowerNow=$source
    AppProcesses=$processes.Count
    TrayId=if ($hosts.Count -eq 1) { $hosts[0].ProcessId }
    TrayStartedUtc=if ($hosts.Count -eq 1) { $hosts[0].CreationDate.ToUniversalTime().ToString('o') }
    Service=$service.State
    ServiceId=$service.ProcessId
}
