# PowerShell 7. A renderer throughput check, separate from idle consumption.
param([switch]$CpuWave, [switch]$RequireGpuWave, [switch]$Natural, [switch]$Sweep, [switch]$Skia, [ValidateRange(5,60)][int]$Seconds = 10, [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'slint')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$exe = "$root/target/$BuildFolder/release/rimepilot-slint.exe"
$start = [Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.Arguments = '--dashboard --managed --benchmark --inspect --theme=6 --smooth --tray-ready'
if ($RequireGpuWave -and ($Skia -or $CpuWave)) {throw 'Use -RequireGpuWave with the default renderer.'}
if ($CpuWave) { $start.Arguments += ' --cpu-wave' }
if ($Sweep -or $RequireGpuWave) {
    . "$PSScriptRoot/bench.ps1"
    $start.Arguments += ' --motion-probe'
}
if ($Skia) { $start.Arguments += ' --skia' }
if ($Natural) {
    if ((!$Sweep -and !$RequireGpuWave) -or $Skia) {throw 'Natural timing requires OpenGL and either -Sweep or -RequireGpuWave.'}
    $null = $start.Environment.Remove('SLINT_DEBUG_PERFORMANCE')
} else {
    $start.Environment['SLINT_DEBUG_PERFORMANCE'] = 'refresh_full_speed,console'
}
$timer = $null
$sent = 0
$hash = (Get-FileHash -LiteralPath $exe).Hash
$app = [Diagnostics.Process]::Start($start)
try {
    $log = $app.StandardError.ReadToEndAsync()
    $output = $app.StandardOutput.ReadToEndAsync()
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (($app.MainWindowHandle -eq [IntPtr]::Zero -or $app.MainWindowTitle -ne "RimePilot • Slint") -and !$app.HasExited -and $watch.Elapsed.TotalSeconds -lt 12) {
        Start-Sleep -Milliseconds 50
        $app.Refresh()
    }
    if ($app.HasExited -or $app.MainWindowHandle -eq [IntPtr]::Zero) { throw 'Renderer unavailable' }
    # Allow one extra second for the first paint and partial sample.
    if ($Sweep) {
        # Target this test window only. No global pointer movement or clicks.
        $hwnd = $app.MainWindowHandle
        $owner = [uint32]0
        $null = [RimeBench]::GetWindowThreadProcessId($hwnd,[ref]$owner)
        if ($owner -ne $app.Id -or $app.MainWindowTitle -ne 'RimePilot • Slint') {throw "Expected isolated dashboard, got $hwnd $owner $($app.MainWindowTitle)"}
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
        $move = [Diagnostics.Stopwatch]::StartNew()
        while ($move.Elapsed.TotalSeconds -lt $Seconds + 3) {
            $t = $move.Elapsed.TotalSeconds
            $across = 0.5 + 0.5 * [Math]::Sin(4.1 * $t)
            $x = 76 + 910 * $across
            switch ([int][Math]::Floor($t) % 4) {
                0 { $x = 90 + 335 * $across; $y = 196 }
                1 { $y = 326 + 34 * [Math]::Cos(6 * $t) }
                2 { $y = 610 }
                3 { $y = 134 + 24 * [Math]::Sin(6 * $t) }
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
    $gpuWave = $lines -match 'wave: GL' -and $lines -notmatch 'Wave fallback:'
    $draws = if ($lines -match 'wave: GL (\d+)') { [int]$Matches[1] } else { 0 }
    if ($RequireGpuWave -and (!$gpuWave -or $draws -lt 2)) {throw "GPU wave unavailable. $lines"}
    # A quiet launch should draw the entry sequence, then keep the texture.
    # Only use the upper bound when forcing redraws on an untouched window.
    $intervals = $null
    if ($lines -match 'interval_us (\d+) (\d+) (\d+) (\d+) (\d+) (\d+)') {
        $effective = [Math]::Round([double]$Matches[1] * 1e6 / [double]$Matches[6],2)
        $intervals = [ordered]@{Count=[int]$Matches[1];Median=[int]$Matches[2];P95=[int]$Matches[3];P99=[int]$Matches[4];Max=[int]$Matches[5]}
    }
    $rows = [regex]::Matches($lines, 'average frames per second: (\d+)')
    $rates = @($rows | Select-Object -Skip 2 -First $Seconds | ForEach-Object { [int]$_.Groups[1].Value })
    if ($Natural -and !$intervals) {throw 'No frame intervals collected'}
    if (!$Natural -and $rates.Count -ne $Seconds) { throw 'Missing Slint frame-rate samples' }
    if ($RequireGpuWave -and !$Natural -and !$Sweep -and $draws -ge ($rates | Measure-Object -Sum).Sum) {
        throw 'Wave did not settle. Keep the pointer outside the test window and repeat.'
    }
    $stats = $rates | Measure-Object -Average -Minimum -Maximum
    [pscustomobject]@{
        BuildSha256=$hash
        Renderer=if ($Skia) {'Skia'} else {'FemtoVG'}
        Wave=if ($gpuWave) {'GL'} elseif ($CpuWave -or $Skia -or $lines -match 'Wave fallback:') {'CPU'} else {'Unverified'}
        GpuWaveDraws=$draws
        Sweep=[bool]$Sweep
        IntervalMicroseconds=$intervals
        Motion='Smooth'
        ForcedRedraw=!$Natural
        PointerMessages=$sent
        FramesPerSecond=$rates
        Mean=if ($Natural) {$effective} else {[Math]::Round($stats.Average,2)}
        Minimum=$stats.Minimum
        Maximum=$stats.Maximum
    }
} finally {
    if ($timer) {$timer.Dispose()}
    $app.StandardInput.Dispose()
    $app.Dispose()
}
