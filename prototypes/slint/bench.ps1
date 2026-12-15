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

function Get-RimeSample($process) {
    $records = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "Name LIKE 'rimepilot%' OR Name LIKE 'msedgewebview2%'" -Property IDProcess,CreatingProcessID,WorkingSetPrivate,PercentProcessorTime,PrivateBytes,HandleCount
    $members = @{}
    $members[$process.Id] = 1
    do {
        $last = $members.Count
        foreach ($rec in $records) {
            if ($members.ContainsKey([int]$rec.CreatingProcessID)) { $members[[int]$rec.IDProcess] = 1 }
        }
    } while ($last -ne $members.Count)
    $list = @($records | Where-Object { $members.ContainsKey([int]$_.IDProcess) })
    if (!$list.Count -or $process.HasExited) { throw 'Dashboard counters unavailable.' }
    $gpu = @{}
    $cpu = @{}
    foreach ($item in $list) { $cpu[[int]$item.IDProcess] = [double]$item.PercentProcessorTime }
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
        Cpu=$cpu; Gpu=$gpu
        Power=[RimeBench]::Source()
        Handles=($list | Measure-Object HandleCount -Sum).Sum
        Commit=($list | Measure-Object PrivateBytes -Sum).Sum / 1MB
        Private=($list | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
        Time=[Diagnostics.Stopwatch]::GetTimestamp() / [double][Diagnostics.Stopwatch]::Frequency
    }
}

function Measure-RimeInterval($process, $Seconds, [scriptblock]$Check = {}, [switch]$Raw) {
    Start-Sleep -Seconds 4
    $first = Get-RimeSample $process
    & $Check $first
    $samples = [Collections.Generic.List[object]]::new()
    $samples.Add($first)
    do {
        Start-Sleep -Milliseconds 900
        $current = Get-RimeSample $process
        & $Check $current
        $samples.Add($current)
    } while ($current.Time - $first.Time -lt $Seconds)
    Get-RimeStatistics $samples -Raw:$Raw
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
        CpuPercent=[Math]::Round($cpu * $factor / [Environment]::ProcessorCount,3)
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

function Wait-RimeWindow($process, $visible, $web = $false) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $windowOwner = $process
    if (!$web) {
        $event = $process.StandardOutput.ReadLineAsync()
        if (!$event.Wait(12000) -or $null -eq $event.Result) { throw 'Tray did not acknowledge dashboard transition' }
        $childId = [int]$event.Result
        if (!$visible -and $childId -eq 0) { return 0 }
        if (!$visible -or $childId -le 0) { throw 'Unexpected renderer lifecycle event' }
        $windowOwner = Get-Process -Id $childId
    }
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

function Send-RimeAction($process, $web, $hwnd, $action) {
    if ($web) {
        $id = [uint32]0
        $null = [RimeBench]::GetWindowThreadProcessId($hwnd,[ref]$id)
        $command = @{h=207; s=200; q=202}[$action]
        if ($id -ne $process.Id -or ![RimeBench]::PostMessageW($hwnd,273,$command,0)) { throw 'Invalid test window' }
    } else {
        $process.StandardInput.Write($action)
        $process.StandardInput.Flush()
    }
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
