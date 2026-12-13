#Requires -RunAsAdministrator
<#
.SYNOPSIS
Start RimePilot in the tray at every logon.

.DESCRIPTION
Registers a scheduled task "RimePilot" that runs "RimePilot.exe --hidden" at logon with
standard user rights (hardware remains locked). It may start on battery, keeps running when unplugged and
has no time limit. Keeping the app running is what makes the Turbo button's fans and LED, the
fan curves and the settings restore after sleep work. Undo with uninstall-autostart.ps1.

The task runs a copy in "C:\Program Files\RimePilot", where only administrators can write.
Run the script again after updating RimePilot.exe to refresh that copy.

.PARAMETER Exe
Path to RimePilot.exe to copy. By default it is looked up next to this folder (release
download) or in ..\target\release (built from source).
#>
param([string]$Exe)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'common.ps1')

$Exe = Install-RustyPredator $Exe
Remove-OldTask $OldAutostartTaskName
$action    = New-ScheduledTaskAction -Execute $Exe -Argument '--hidden'
$trigger   = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName $AutostartTaskName -Action $action -Trigger $trigger -Principal $principal `
    -Settings (New-RustyPredatorTaskSettings) -Force | Out-Null
Write-Host "task:      '$AutostartTaskName' -> $Exe --hidden at logon"
Write-Host ''
Write-Host 'Done. RimePilot will start in the tray at your next logon.'
