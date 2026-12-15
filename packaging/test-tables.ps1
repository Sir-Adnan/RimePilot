#Requires -Version 7.2
# Query the actual linked MSI database in read-only mode. No install or repair.
param([Parameter(Mandatory)][string]$File)
$ErrorActionPreference='Stop'
$msi=New-Object -ComObject WindowsInstaller.Installer
$db=$msi.OpenDatabase((Resolve-Path -LiteralPath $File).Path,0)

function Get-RimeRows([string]$Sql,[int]$Columns) {
    $view=$db.OpenView($Sql)
    try {
        $null=$view.Execute()
        while ($row=$view.Fetch()) {
            (1..$Columns | ForEach-Object {$row.StringData($_)}) -join '|'
        }
    } finally { $null=$view.Close() }
}
function Assert-RimeTable([string]$Sql,[int]$Columns,[string[]]$Expected) {
    $rows=@(Get-RimeRows $Sql $Columns)
    if (!$rows -or (Compare-Object $rows $Expected -CaseSensitive)) {
        throw "Unexpected installer rows in $Sql ($rows)"
    }
}

Assert-RimeTable 'SELECT Name,ServiceType,StartType,Arguments,Component_ FROM ServiceInstall' 5 @(
    'RimePilotControl|16|3|--owner [UserSID]|Controller')
# 0xa2 = stop on install and uninstall, delete on uninstall, never start.
Assert-RimeTable 'SELECT Name,Event,Wait,Component_ FROM ServiceControl' 4 @('RimePilotControl|162|1|Controller')
Assert-RimeTable 'SELECT Name,Event,ConfigType,Argument,Component_ FROM MsiServiceConfig' 5 @(
    'RimePilotControl|5|6|SeChangeNotifyPrivilege[~]SeImpersonatePrivilege|Controller')
Assert-RimeTable 'SELECT LockObject,SDDLText FROM MsiLockPermissionsEx' 2 @(
    'Control|D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x15;;;<[%USERDOMAIN]\[%USERNAME]>)')
Assert-RimeTable 'SELECT Directory_,Target FROM Shortcut' 2 @('DesktopFolder|[#Exe]','ProgramMenuFolder|[#Exe]')
Assert-RimeTable 'SELECT Feature,Level FROM Feature' 2 @('RimePilot|1','Hardware|1','Shortcut|1')
Assert-RimeTable 'SELECT Feature_,Component_ FROM FeatureComponents' 2 @(
    'RimePilot|Client','RimePilot|Resources','Hardware|Controller','Shortcut|DesktopLink')
$props=Get-RimeRows 'SELECT * FROM Property' 2
$version=($props -cmatch '^ProductVersion\|') -replace '^ProductVersion\|',''
$guards=Get-RimeRows 'SELECT VersionMin,VersionMax,Attributes,ActionProperty FROM Upgrade' 4
$conditions=Get-RimeRows 'SELECT Condition FROM LaunchCondition' 1
# OnlyDetect | VersionMinInclusive | VersionMaxInclusive
if ("$version|$version|770|SAMEVERSIONFOUND" -notin $guards -or
    'Installed OR ACTION="ADMIN" OR NOT SAMEVERSIONFOUND' -notin $conditions) {
    throw 'Expected a guard against installing a second build of the same version.'
}
$dirs=Get-RimeRows 'SELECT * FROM Directory' 3
if ('ALLUSERS|1' -notin $props -or !($dirs -match '^AppFolder\|ProgramFiles64Folder\|(.+\|)?RimePilot$')) {
    throw 'Expected a machine install in Program Files.'
}
foreach ($value in 'RpService|1','RpDesktop|1','RPLANGUAGE|en') {
    if ($value -notin $props) {throw "Missing wizard default $value"}
}
$controls=Get-RimeRows 'SELECT Dialog_,Control,Type,Property FROM Control' 4
$events = Get-RimeRows 'SELECT Dialog_,Control_,Event,Argument,Condition FROM ControlEvent' 5
foreach ($dialog in 'PilotEN','PilotFA') {
    foreach ($field in 'Service|CheckBox|RpService','Desktop|CheckBox|RpDesktop','ServiceHint|Text|','DesktopHint|Text|') {
        if ("$dialog|$field" -notin $controls) {throw "Missing setup control $dialog $field"}
    }
    $next = if ($dialog -eq 'PilotEN') {'PilotFA'} else {'PilotEN'}
    $language = if ($dialog -eq 'PilotEN') {'fa'} else {'en'}
    foreach ($row in "Switch|[RPLANGUAGE]|$language|1","Switch|NewDialog|$next|1",
        'Install|AddLocal|Hardware|RpService','Install|Remove|Hardware|NOT RpService',
        'Install|AddLocal|Shortcut|RpDesktop','Install|Remove|Shortcut|NOT RpDesktop',
        'Install|EndDialog|Return|OutOfDiskSpace <> 1','Cancel|EndDialog|Exit|1') {
        if ("$dialog|$row" -notin $events) {throw "Missing wizard action $dialog $row"}
    }
}
foreach ($row in 'VerifyReadyDlg|Repair|Reinstall|All|OutOfDiskSpace <> 1',
    'VerifyReadyDlg|Remove|Remove|All|OutOfDiskSpace <> 1') {
    if ($row -notin $events) {throw "Missing maintenance action $row"}
}
$sequence=@{}
foreach ($line in (Get-RimeRows 'SELECT Action,Sequence FROM InstallExecuteSequence' 2)) {
    $name,$number=$line.Split('|')
    $sequence[$name]=[int]$number
}
if (!$sequence.InstallServices -or $sequence.MsiConfigureServices -le $sequence.InstallServices -or
    $sequence.StartServices -le $sequence.MsiConfigureServices) { throw 'Incorrect service configuration order.' }
Write-Output 'Verified machine setup, feature defaults, shortcuts, service permissions, startup and removal.'
