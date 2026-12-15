# Read-only sampler for an already running dashboard. No command lines or process names are exported.
[CmdletBinding()]
param(
    [ValidateSet('Idle','Gaming','Tray')][string]$Scenario = 'Idle',
    [ValidateRange(2,3600)][int]$Seconds = 60,
    [ValidateRange(0,2147483647)][int]$ProcessId = 0
)
$ErrorActionPreference = 'Stop'
$cores = [Environment]::ProcessorCount

function Get-RimePilotCounters {
    $fields = 'Name','ProcessId','ParentProcessId','CreationDate','KernelModeTime','UserModeTime','WorkingSetSize'
    $records = @(Get-CimInstance -ClassName Win32_Process -Filter "Name='RimePilot.exe' OR Name='msedgewebview2.exe'" -Property $fields)
    $roots = @($records | Where-Object {
        $_.Name -eq 'RimePilot.exe' -and ($ProcessId -eq 0 -or $_.ProcessId -eq $ProcessId)
    })
    if (!$roots.Count) { throw 'Start RimePilot first or check the selected process ID.' }
    $members = @{}
    foreach ($root in $roots) { $members[$root.ProcessId] = $root }
    do {
        $before = $members.Count
        foreach ($item in $records) {
            $parent = $members[$item.ParentProcessId]
            if ($parent -and $item.CreationDate -ge $parent.CreationDate) {
                $members[$item.ProcessId] = $item
            }
        }
    } while ($members.Count -gt $before)
    $times = @{}
    $bytes = 0
    foreach ($item in $members.Values) {
        if ($null -in @($item.KernelModeTime,$item.UserModeTime,$item.WorkingSetSize,$item.CreationDate)) {
            throw 'Windows did not return all counters. Try a single dashboard process in read-only mode.'
        }
        $key = "$($item.ProcessId)/$($item.CreationDate.Ticks)"
        $times[$key] = [double]$item.KernelModeTime + [double]$item.UserModeTime
        $bytes += [double]$item.WorkingSetSize
    }
    [pscustomobject]@{ Times = $times; MiB = $bytes / 1MB }
}

$previous = Get-RimePilotCounters
$clock = [Diagnostics.Stopwatch]::StartNew()
$last = 0.0
$results = do {
    Start-Sleep -Seconds 1
    $current = Get-RimePilotCounters
    $now = $clock.Elapsed.TotalSeconds
    $ticks = 0.0
    foreach ($key in $current.Times.Keys) {
        if ($previous.Times.ContainsKey($key)) {
            $ticks += [Math]::Max(0.0, $current.Times[$key] - $previous.Times[$key])
        }
    }
    [pscustomobject]@{
        Cpu = 100 * $ticks / [TimeSpan]::TicksPerSecond / ($now - $last) / $cores
        MiB = $current.MiB
        Processes = $current.Times.Count
    }
    $previous = $current
    $last = $now
} while ($last -lt $Seconds)
$cpuStats = $results | Measure-Object -Property Cpu -Average -Maximum
$memoryStats = $results | Measure-Object -Property MiB -Average -Maximum
[pscustomobject]@{
    Scenario = $Scenario
    DurationSeconds = [Math]::Round($last,1)
    Samples = $cpuStats.Count
    PeakProcesses = ($results | Measure-Object -Property Processes -Maximum).Maximum
    MeanCpuPercent = [Math]::Round($cpuStats.Average,2)
    PeakCpuPercent = [Math]::Round($cpuStats.Maximum,2)
    MeanWorkingSetMiB = [Math]::Round($memoryStats.Average,1)
    PeakWorkingSetMiB = [Math]::Round($memoryStats.Maximum,1)
}
