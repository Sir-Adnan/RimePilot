# Shared Windows counters and test window protocol. Dot-source from the benchmark scripts.
if (!('RimeBench' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class RimeBench {
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint msg, IntPtr wp, IntPtr lp);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out Bounds r);
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
    [DllImport("kernel32.dll")] private static extern bool GetSystemPowerStatus(out Power p);
    [StructLayout(LayoutKind.Sequential)] private struct Power {
        public byte ac, flags, percent, saver;
        public uint life, full;
    }
    public static string Source() {
        if (!GetSystemPowerStatus(out var p)) return "Unknown";
        return p.ac == 0 ? "Battery" : p.ac == 1 ? "AC" : "Unknown";
    }
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    private static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string name);
    public static bool SimulateResume(uint host) {
        IntPtr w = IntPtr.Zero;
        while ((w = FindWindowExW(IntPtr.Zero, w, "RimePilot.Slint.Tray", "RimePilot Tray")) != IntPtr.Zero) {
            GetWindowThreadProcessId(w, out uint owner);
            if (owner == host) return PostMessageW(w, 0x218, (IntPtr)0x12, IntPtr.Zero);
        }
        return false;
    }
    public struct Bounds { public int x, y, right, bottom; }
}
"@
}

function Get-RimePacing([string]$Log) {
    $stages = @{}
    foreach ($stage in 'interval','render','between') {
        $rows = [regex]::Matches($Log, "(?m)^$($stage)_us (\d+) (\d+) (\d+) (\d+) (\d+) (\d+)\r?$")
        if ($rows.Count -gt 1) {throw 'Multiple rendering contexts in timing sample.'}
        if (!$rows.Count) {continue}
        $g = $rows[0].Groups
        $stages[$stage] = [ordered]@{
            Count=[int]$g[1].Value; Median=[long]$g[2].Value; P95=[long]$g[3].Value
            P99=[long]$g[4].Value; Max=[long]$g[5].Value; Total=[long]$g[6].Value
        }
    }
    $times = $stages.interval
    if (!$times) {return}
    if ($times.Count -le 0 -or $times.Total -le 0) {throw 'Empty interval sample.'}
    # 0.3.2 only emits intervals. Never report missing timing stages as zero.
    if ($stages.render -or $stages.between -or $Log.Contains('variation_us ')) {
        if ($stages.render.Count -ne $times.Count -or $stages.between.Count -ne $times.Count -or
            $Log -notmatch '(?m)^variation_us (\d+) (\d+)\r?$') {throw 'Incomplete rendering probe.'}
        $times.MedianAbsoluteDeviation = [long]$Matches[1]
        $times.Above1p5Median = [int]$Matches[2]
        $remainder = $times.Total - $stages.render.Total - $stages.between.Total
        # Each pair of independently truncated microsecond values loses at most 1 us.
        if ($remainder -lt 0 -or $remainder -gt $times.Count -or $times.Above1p5Median -gt $times.Count) {
            throw 'Inconsistent rendering probe.'
        }
    }
    [pscustomobject]@{
        Interval=$times; Render=$stages.render; Between=$stages.between
        Mean=[Math]::Round($times.Count * 1e6 / $times.Total,2)
    }
}

# In the raw counter class ElapsedTime is the process start timestamp.
# Windows may reuse an old parent's PID for a new, unrelated process.
function Get-RimeMembers($records, [int]$HostId, [int]$ServiceId=0) {
    $members = @{}
    foreach ($rec in $records) {
        $id = [int]$rec.IDProcess
        if ($id -eq $HostId -or ($ServiceId -and $id -eq $ServiceId)) {
            $members[$id] = [uint64]$rec.ElapsedTime
        }
    }
    if (!$members.ContainsKey($HostId) -or ($ServiceId -and !$members.ContainsKey($ServiceId))) {
        throw 'Missing process counters.'
    }
    do {
        $last = $members.Count
        foreach ($rec in $records) {
            $parentId = [int]$rec.CreatingProcessID
            if ($members.ContainsKey($parentId) -and [uint64]$rec.ElapsedTime -ge $members[$parentId]) {
                $members[[int]$rec.IDProcess] = [uint64]$rec.ElapsedTime
            }
        }
    } while ($last -ne $members.Count)
    return $members
}

function Get-RimeSample($process, [int]$ServiceId=0) {
    $records = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "Name LIKE 'rimepilot%'" -Property IDProcess,CreatingProcessID,ElapsedTime,WorkingSetPrivate,PercentProcessorTime,PrivateBytes,HandleCount
    $members = Get-RimeMembers $records $process.Id $ServiceId
    $list = @($records | Where-Object { $members.ContainsKey([int]$_.IDProcess) })
    if (!$list.Count -or $process.HasExited) { throw 'Dashboard counters unavailable.' }
    $gpu = @{}
    $cpu = @{}
    $resident = @{}
    foreach ($item in $list) {
        $cpu[[int]$item.IDProcess] = [double]$item.PercentProcessorTime
        $resident[[int]$item.IDProcess] = $item.WorkingSetPrivate / 1MB
    }
    try {
        $engines = Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUEngine -Property Name,RunningTime -ErrorAction Stop
    } catch [Microsoft.Management.Infrastructure.CimException] {
        # Some systems expose no GPU engine counters. Keep CPU and memory usable.
        $engines = @()
    }
    foreach ($e in $engines) {
        if ($e.Name -match '^pid_(\d+)_(.+)$' -and $members.ContainsKey([int]$Matches[1])) {
            $gpu[$e.Name] = [double]$e.RunningTime
        }
    }
    [pscustomobject]@{
        Cpu=$cpu; Gpu=$gpu; Resident=$resident; Started=$members
        Power=[RimeBench]::Source()
        Handles=($list | Measure-Object HandleCount -Sum).Sum
        Commit=($list | Measure-Object PrivateBytes -Sum).Sum / 1MB
        Private=($list | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
        Time=[Diagnostics.Stopwatch]::GetTimestamp() / [double][Diagnostics.Stopwatch]::Frequency
    }
}

function Measure-RimeInterval($process, $Seconds, [scriptblock]$Check = {}, [switch]$Raw, [int]$ServiceId=0) {
    Start-Sleep -Seconds 4
    $first = Get-RimeSample $process -ServiceId $ServiceId
    & $Check $first
    $samples = [Collections.Generic.List[object]]::new()
    $samples.Add($first)
    do {
        Start-Sleep -Milliseconds 900
        $current = Get-RimeSample $process -ServiceId $ServiceId
        & $Check $current
        $samples.Add($current)
    } while ($current.Time - $first.Time -lt $Seconds)
    Get-RimeStatistics $samples -Raw:$Raw
}

function Get-RimeCpuPercent([double]$Ticks, [double]$Seconds) {
    if ($Ticks -lt 0 -or $Seconds -le 0) { throw 'Invalid CPU interval.' }
    [Math]::Round(100 * $Ticks / 1e7 / $Seconds / [Environment]::ProcessorCount, 3)
}

function Get-RimeStatistics($samples, [switch]$Raw) {
    $first = $prior = $samples[0]
    $span = $samples[-1].Time - $first.Time
    if ($span -le 0) { throw 'At least two distinct sample times are required.' }
    $cpu = 0.0
    $gpu = @{}
    for ($i=1; $i -lt $samples.Count; $i++) {
        $current = $samples[$i]
        foreach ($id in $current.Cpu.Keys) {
            if ($prior.Cpu.ContainsKey($id)) { $cpu += [Math]::Max(0.0, $current.Cpu[$id] - $prior.Cpu[$id]) }
        }
        foreach ($k in $current.Gpu.Keys) {
            if (!$prior.Gpu.ContainsKey($k)) { continue }
            $engine = $k -replace '^pid_\d+_', ''
            $gpu[$engine] += [Math]::Max(0.0, $current.Gpu[$k] - $prior.Gpu[$k])
        }
        $prior = $current
    }
    $factor = 100 / 1e7 / $span
    $memory = $samples.Private
    $result = [pscustomobject]@{
        PowerSources=@($samples.Power | Sort-Object -Unique)
        DeltaHandles=$current.Handles - $first.Handles
        DeltaCommitMiB=[Math]::Round($current.Commit - $first.Commit,2)
        DeltaPrivateMiB=[Math]::Round($current.Private - $first.Private,2)
        PeakCommitMiB=[Math]::Round(($samples.Commit | Measure-Object -Maximum).Maximum,2)
        Duration=[Math]::Round($span,2)
        Samples=$memory.Count
        Processes=$current.Cpu.Count
        CpuPercent=Get-RimeCpuPercent $cpu $span
        GpuEnginePercent=if ($gpu.Count) { [Math]::Round(($gpu.Values | Measure-Object -Maximum).Maximum * $factor,3) }
        MeanPrivateMiB=[Math]::Round(($memory | Measure-Object -Average).Average,2)
        PeakPrivateMiB=[Math]::Round(($memory | Measure-Object -Maximum).Maximum,2)
    }
    if ($Raw) {
        $series = foreach ($sample in $samples) {
            [pscustomobject]@{
                Seconds=[Math]::Round($sample.Time - $first.Time,2)
                PrivateMiB=[Math]::Round($sample.Private,3)
                CommitMiB=[Math]::Round($sample.Commit,3)
                Handles=$sample.Handles
            }
        }
        $result | Add-Member -NotePropertyName Series -NotePropertyValue @($series)
    }
    $result
}

function Wait-RimeWindow($process, $visible) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $event = $process.StandardOutput.ReadLineAsync()
    if (!$event.Wait(12000) -or $null -eq $event.Result) { throw 'Tray did not acknowledge dashboard transition' }
    $childId = [int]$event.Result
    if (!$visible -and $childId -eq 0) { return 0 }
    if (!$visible -or $childId -le 0) { throw 'Unexpected renderer lifecycle event' }
    $windowOwner = Get-Process -Id $childId
    while ($watch.Elapsed.TotalSeconds -lt 12) {
        $windowOwner.Refresh()
        if ($process.HasExited) { throw "Unexpected exit $($process.ExitCode)" }
        $hwnd = $windowOwner.MainWindowHandle
        $rect = New-Object RimeBench+Bounds
        $shown = $hwnd -and [RimeBench]::GetWindowRect($hwnd,[ref]$rect) -and ($rect.right - $rect.x -gt 400)
        if ($shown -eq $visible) { return $hwnd }
        Start-Sleep -Milliseconds 10
    }
    throw "Timeout waiting for visibility $visible"
}

function Wait-RimeMinimizeState($Window, [bool]$Minimized) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ([RimeBench]::IsWindowVisible($Window) -and [RimeBench]::IsIconic($Window) -eq $Minimized) { return }
        Start-Sleep -Milliseconds 25
    } while ($timer.ElapsedMilliseconds -lt 5000)
    throw "Timeout waiting for minimized=$Minimized, visible=$([RimeBench]::IsWindowVisible($Window))"
}

function Set-RimeMinimized($Window) {
    # A newly created window can still receive a startup show request from the renderer.
    Start-Sleep -Milliseconds 350
    if (![RimeBench]::PostMessageW($Window,0x112,0xF020,0)) { throw 'Minimize request failed.' }
    Wait-RimeMinimizeState $Window $true
}

# Per-run percentiles stay separate from the pooled count of long intervals.
# Pre-7.2 reports have no render stages or variation counters.
function Get-RimeMotionSummary([object[]]$Runs) {
    if (!$Runs.Count) { throw 'No renderer measurements.' }
    $intervals = @($Runs | ForEach-Object { $_.IntervalMicroseconds })
    $count = ($intervals | ForEach-Object { $_.Count } | Measure-Object -Sum).Sum
    if (!$count) { throw 'No renderer intervals.' }
    $detailed = @($Runs | Where-Object {
        $null -ne $_.RenderMicroseconds -and $null -ne $_.IntervalMicroseconds.Above1p5Median
    }).Count -eq $Runs.Count
    [pscustomobject]@{
        Folder=$Runs[0].Folder
        Runs=$Runs.Count
        MeanFramesPerSecond=[Math]::Round(($Runs.Mean | Measure-Object -Average).Average,2)
        MeanP95ms=[Math]::Round(($intervals.P95 | Measure-Object -Average).Average / 1000,3)
        MeanP99ms=[Math]::Round(($intervals.P99 | Measure-Object -Average).Average / 1000,3)
        WorstGapMs=($intervals.Max | Measure-Object -Maximum).Maximum / 1000
        MeanRenderP95ms=if ($detailed) { [Math]::Round(($Runs.RenderMicroseconds.P95 | Measure-Object -Average).Average / 1000,3) }
        MeanMadUs=if ($detailed) { [Math]::Round(($intervals.MedianAbsoluteDeviation | Measure-Object -Average).Average,1) }
        Frames=$count
        Above1p5Median=if ($detailed) { ($intervals.Above1p5Median | Measure-Object -Sum).Sum }
        LongIntervalPercent=if ($detailed) { [Math]::Round(100 * ($intervals.Above1p5Median | Measure-Object -Sum).Sum / $count,3) }
    }
}
