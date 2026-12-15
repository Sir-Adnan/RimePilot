# Observe an existing instance. Never start, exit or change a dashboard or helper.
#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateRange(1,2147483647)][int]$HostId,
    [ValidateRange(5,3600)][int]$Seconds = 30,
    [switch]$IncludeService,
    [switch]$Raw
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
$processes = @(Get-CimInstance Win32_Process -Filter "Name='RimePilot.exe'" -Property ProcessId,ParentProcessId,CommandLine)
$roots = @($processes | Where-Object {
    $_.CommandLine -and $_.ParentProcessId -notin $processes.ProcessId -and
    $_.CommandLine -notmatch '\s--(dashboard|hardware|frames|sensors|battery-\S+|validate-hardware|status|identify|compatibility)(\s|$)' -and
    (!$HostId -or $_.ProcessId -eq $HostId)
})
if ($roots.Count -ne 1) {throw 'Expected one active RimePilot tray host. Specify its process ID with -HostId if multiple instances are running.'}
$parent = Get-Process -Id $roots[0].ProcessId
try {
    if ($parent.ProcessName -ne 'RimePilot' -or !$parent.Path) {throw 'Tray host is no longer available.'}
    $version = $parent.FileVersion
    $digest = (Get-FileHash -LiteralPath $parent.Path -Algorithm SHA256).Hash
    # SCM launches the service outside the tray process tree.
    $serviceId = 0
    if ($IncludeService) {
        $svc = Get-CimInstance Win32_Service -Filter "Name='RimePilotControl'" -Property State,ProcessId
        $expected = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'RimePilot/RimePilot.exe'
        if (!$svc -or $svc.State -ne 'Running' -or !$svc.ProcessId -or $parent.Path -ne $expected) {
            throw 'Expected a running RimePilotControl service and its protected tray host.'
        }
        $serviceId = [int]$svc.ProcessId
        $serviceProcess = Get-CimInstance Win32_Process -Filter "ProcessId=$serviceId AND Name='RimePilotService.exe'" -Property ProcessId,ParentProcessId,CommandLine
        if (!$serviceProcess) {throw 'Service process unavailable.'}
        $processes += $serviceProcess
    }
    $byProcess = @{}
    $check = {
        param($sample)
        if ($serviceId -and !$sample.Cpu.ContainsKey($serviceId)) {throw 'Service counter missing or session ended.'}
        if (!$byProcess.Count) {
            foreach ($id in $sample.Cpu.Keys) {
                $record = $processes | Where-Object ProcessId -eq $id
                if (!$record) {throw 'Process group changed during warmup. Retry after the session settles.'}
                $role = if ($id -eq $serviceId) {'Service'} elseif ($id -eq $parent.Id) {'Tray'} elseif ($record.CommandLine -match '\s--dashboard(\s|$)') {'Dashboard'} else {'Helper'}
                $byProcess[$id] = [pscustomobject]@{Role=$role; Started=$sample.Started[$id]; Sum=0.0; Peak=0.0}
            }
        }
        if ($sample.Cpu.Count -ne $byProcess.Count) {throw 'Process group changed. Measure each stable state separately.'}
        foreach ($id in $sample.Cpu.Keys) {
            if (!$byProcess.ContainsKey($id) -or $byProcess[$id].Started -ne $sample.Started[$id]) {throw 'A process was replaced during measurement.'}
            $byProcess[$id].Sum += $sample.Resident[$id]
            $byProcess[$id].Peak = [Math]::Max($byProcess[$id].Peak,$sample.Resident[$id])
        }
    }
    $summary = Measure-RimeInterval $parent $Seconds $check -Raw:$Raw -ServiceId $serviceId
    $roles = foreach ($row in $byProcess.Values) {
        [pscustomobject]@{
            Role=$row.Role
            MeanPrivateMiB=[Math]::Round($row.Sum / $summary.Samples,2)
            PeakPrivateMiB=[Math]::Round($row.Peak,2)
        }
    }
    [pscustomobject]@{Version=$version; SHA256=$digest; Components=@($roles | Sort-Object Role); Total=$summary}
} finally {
    $parent.Dispose()
}
