# PowerShell 7. A renderer throughput check, separate from idle consumption.
param(
    [switch]$CpuWave, [switch]$RequireGpuWave, [switch]$Natural,
    [switch]$Sweep, [switch]$Replay, [switch]$Skia, [switch]$Fans,
    [ValidateSet('All','Profiles','Thermals','Metrics','Banner','Battery','Charts')][string]$SweepRegion = 'All',
    [ValidateRange(5,60)][int]$Seconds = 10,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'native'
)
$ErrorActionPreference = 'Stop'
if (!$Sweep -and $SweepRegion -ne 'All') {throw 'Use -Sweep with -SweepRegion.'}
. "$PSScriptRoot/bench.ps1"
$root = (Resolve-Path "$PSScriptRoot/..").Path
$exe = "$root/target/$BuildFolder/release/RimePilot.exe"
$start = [Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Arguments = '--dashboard --managed --benchmark --inspect --theme=6 --smooth --tray-ready'
if ($RequireGpuWave -and ($Skia -or $CpuWave)) {throw 'Use -RequireGpuWave with the default renderer.'}
if ($CpuWave) { $start.Arguments += ' --cpu-wave' }
if ($Fans) {
    if (!$Natural -or !$RequireGpuWave -or $Sweep -or $Replay) {
        throw 'Use -Fans with -Natural -RequireGpuWave and no replay or sweep.'
    }
    $start.Arguments += ' --fan-probe'
}
if ($Replay) {
    if ($Skia -or $Sweep) {throw 'Use -Replay on OpenGL without -Sweep.'}
    $start.Arguments += ' --motion-replay'
}
if ($Sweep -or $Replay -or $RequireGpuWave) {
    $start.Arguments += ' --motion-probe'
}
if ($Skia) { $start.Arguments += ' --skia' }
if ($Natural) {
    if ((!$Sweep -and !$Replay -and !$RequireGpuWave) -or $Skia) {throw 'Natural timing requires OpenGL and -Sweep, -Replay or -RequireGpuWave.'}
    $null = $start.Environment.Remove('SLINT_DEBUG_PERFORMANCE')
} else {
    $start.Environment['SLINT_DEBUG_PERFORMANCE'] = 'refresh_full_speed,console'
}
$timer = $null
$sent = 0
$hash = (Get-FileHash -LiteralPath $exe).Hash
$power = [RimeBench]::Source()
$app = [Diagnostics.Process]::Start($start)
try {
    $log = $app.StandardError.ReadToEndAsync()
    $output = $app.StandardOutput.ReadToEndAsync()
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (($app.MainWindowHandle -eq [IntPtr]::Zero -or $app.MainWindowTitle -ne "RimePilot") -and !$app.HasExited -and $watch.Elapsed.TotalSeconds -lt 12) {
        Start-Sleep -Milliseconds 50
        $app.Refresh()
    }
    if ($app.HasExited -or $app.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Renderer unavailable' }
    # Allow one extra second for the first paint and partial sample.
    $usage = $null
    if ($Fans) {
        $usage = Measure-RimeInterval $app $Seconds
        if ($usage.PowerSources.Count -ne 1) {throw 'Power changed during fan probe.'}
    } elseif ($Sweep) {
        # Target this test window only. No global pointer movement or clicks.
        $hwnd = $app.MainWindowHandle
        $owner = [uint32]0
        $null = [RimeBench]::GetWindowThreadProcessId($hwnd,[ref]$owner)
        if ($owner -ne $app.Id -or $app.MainWindowTitle -ne 'RimePilot') {throw "Expected isolated dashboard, got $hwnd $owner $($app.MainWindowTitle)"}
        $scale = [RimeBench]::GetDpiForSystem() / 96.0
        # A local high resolution waitable timer avoids the system 15.6 ms
        # sleep quantum. No changes to the system timer period.
        if (!('RimeSweepTimer' -as [type])) {
            Add-Type @"
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class RimeSweepTimer {
    [DllImport("kernel32.dll")] public static extern SafeWaitHandle CreateWaitableTimerExW(IntPtr sa,IntPtr name,uint flags,uint access);
    [DllImport("kernel32.dll")] public static extern bool SetWaitableTimer(SafeWaitHandle timer,ref long due,int repeat,IntPtr apc,IntPtr arg,bool resume);
    [DllImport("kernel32.dll")] public static extern uint WaitForSingleObject(SafeWaitHandle timer,uint timeout);
    public static void Delay(SafeWaitHandle timer) {
        long due=-40000;
        if(!SetWaitableTimer(timer,ref due,0,IntPtr.Zero,IntPtr.Zero,false) || WaitForSingleObject(timer,1000)!=0)
            throw new InvalidOperationException("Pointer timer failed");
    }
}
"@
        }
        $timer = [RimeSweepTimer]::CreateWaitableTimerExW(0,0,2,0x100002)
        if ($timer.IsInvalid) {throw 'High resolution timer unavailable'}
        $area = @{'All'=-1;'Profiles'=0;'Thermals'=1;'Metrics'=2;'Banner'=3;'Battery'=4;'Charts'=5}[$SweepRegion]
        $move = [Diagnostics.Stopwatch]::StartNew()
        while ($move.Elapsed.TotalSeconds -lt $Seconds + 3) {
            $t = $move.Elapsed.TotalSeconds
            $across = 0.5 + 0.5 * [Math]::Sin(4.1 * $t)
            $x = 76 + 910 * $across
            $segment = if ($area -lt 0) {[int][Math]::Floor($t) % 4} else {$area}
            switch ($segment) {
                0 { $x = 90 + 335 * $across; $y = 196 }
                1 { $y = 326 + 34 * [Math]::Cos(6 * $t) }
                2 { $y = 610 }
                3 { $y = 134 + 24 * [Math]::Sin(6 * $t) }
                4 { $x = 760 + 210 * $across; $y = 610 }
                5 { $x = 100 + 535 * $across; $y = 610 }
            }
            if (![RimeBench]::PostMessageW($hwnd,512,0,(([int]($y * $scale) -shl 16) -bor [int]($x * $scale)))) {throw 'Pointer sweep failed'}
            $sent++
            [RimeSweepTimer]::Delay($timer)
        }
    } else {
        Start-Sleep -Seconds ($Seconds + 3)
    }
    if ($app.HasExited) { throw 'Renderer exited early' }
    $app.StandardInput.Write('q')
    $app.StandardInput.Flush()
    if (!$app.WaitForExit(10000) -or $app.ExitCode) { throw 'Renderer failed to exit normally' }
    $null = $output.GetAwaiter().GetResult()
    $lines = $log.GetAwaiter().GetResult()
    if ($Fans -and $lines -notmatch 'fans: simulated RPM') {throw 'Missing simulated fan readings.'}
    if ($Replay -and $lines -notmatch 'replay: profiles and chart') {throw "Missing profile or chart response. $lines"}
    $gpuWave = $lines -match 'wave: GL' -and $lines -notmatch 'Wave fallback:'
    $draws = if ($lines -match 'wave: GL (\d+)') { [int]$Matches[1] } else { 0 }
    if ($RequireGpuWave -and (!$gpuWave -or $draws -lt 2)) {throw "GPU wave unavailable. $lines"}
    # A quiet launch should draw the entry sequence, then keep the texture.
    # Only use the upper bound when forcing redraws on an untouched window.
    if ($power -ne [RimeBench]::Source()) { throw 'Power source changed during timing.' }
    $timings = Get-RimePacing $lines
    $rows = [regex]::Matches($lines, 'average frames per second: (\d+)')
    $rates = @($rows | Select-Object -Skip 2 -First $Seconds | ForEach-Object { [int]$_.Groups[1].Value })
    if ($Natural -and !$timings) {throw 'No frame intervals collected'}
    if (!$Natural -and $rates.Count -ne $Seconds) { throw 'Missing Slint frame-rate samples' }
    if ($RequireGpuWave -and !$Natural -and !$Sweep -and !$Replay -and $draws -ge ($rates | Measure-Object -Sum).Sum) {
        throw 'Wave did not settle. Keep the pointer outside the test window and repeat.'
    }
    $stats = $rates | Measure-Object -Average -Minimum -Maximum
    [pscustomobject]@{
        BuildSha256=$hash
        Renderer=if ($Skia) {'Skia'} else {'FemtoVG'}
        Wave=if ($gpuWave) {'GL'} elseif ($CpuWave -or $Skia -or $lines -match 'Wave fallback:') {'CPU'} else {'Unverified'}
        GpuWaveDraws=$draws
        FanProbe=[bool]$Fans
        Resources=$usage
        Sweep=[bool]$Sweep
        SweepRegion=if ($Sweep) {$SweepRegion}
        Replay=[bool]$Replay
        Power=$power
        IntervalMicroseconds=$timings.Interval
        RenderMicroseconds=$timings.Render
        BetweenMicroseconds=$timings.Between
        Motion='Smooth'
        ForcedRedraw=!$Natural
        PointerMessages=$sent
        FramesPerSecond=$rates
        Mean=if ($Natural) {$timings.Mean} else {[Math]::Round($stats.Average,2)}
        Minimum=$stats.Minimum
        Maximum=$stats.Maximum
    }
} finally {
    if ($timer) {$timer.Dispose()}
    $app.StandardInput.Dispose()
    $app.Dispose()
}
