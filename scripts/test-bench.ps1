# Pure counter fixtures. Requires no graphics context or dashboard.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
if ((Get-RimeCpuPercent 10000000 2) -ne [Math]::Round(50 / [Environment]::ProcessorCount,3)) {
    throw 'Component CPU time must use the same normalization as the full group.'
}
foreach ($case in @(@(-1,1),@(1,0))) {
    $rejected=$false
    try { $null=Get-RimeCpuPercent $case[0] $case[1] } catch { $rejected=$true }
    if (!$rejected) { throw 'Counter reset or invalid sample time accepted.' }
}
$group = @(
    @{IDProcess=1; CreatingProcessID=7; ElapsedTime=300}
    @{IDProcess=2; CreatingProcessID=1; ElapsedTime=100}
    @{IDProcess=3; CreatingProcessID=2; ElapsedTime=120}
    @{IDProcess=4; CreatingProcessID=1; ElapsedTime=301}
    @{IDProcess=5; CreatingProcessID=9; ElapsedTime=305}
)
$members = Get-RimeMembers $group 1 5
if ($members.Count -ne 3 -or $members[1] -ne 300 -or $members[4] -ne 301 -or $members[5] -ne 305) {
    throw 'Reused parent PID or independent service accounting failed.'
}
if ((Get-RimeMembers $group 1).Count -ne 2) {throw 'Unexpected service in a tray-only group.'}
$samples = foreach ($i in 0..2) {
    [pscustomobject]@{
        Time=9+$i; Power='AC'; Commit=10-$i; Private=4+$i; Handles=33+$i
        Cpu=@{1=5000000*$i; 2=2500000*$i}
        Gpu=@{pid_1_a=1000000*$i; pid_2_a=2000000*$i; pid_1_b=2500000*$i}
    }
}
$result = Get-RimeStatistics $samples -Raw
if ($result.Samples -ne 3 -or $result.Duration -ne 2 -or $result.Series[-1].Seconds -ne 2 -or
    $result.MeanPrivateMiB -ne 5 -or $result.PeakPrivateMiB -ne 6 -or $result.DeltaCommitMiB -ne -2 -or
    $result.DeltaPrivateMiB -ne 2 -or $result.DeltaHandles -ne 2 -or $result.GpuEnginePercent -ne 30 -or
    $result.CpuPercent -ne [Math]::Round(75 / [Environment]::ProcessorCount,3)) {
    throw 'Counter aggregation failed.'
}
foreach ($s in $samples) { $s.Gpu = @{} }
$samples[2].Cpu = @{1=0; 3=40000000}
$result = Get-RimeStatistics $samples
if ($null -ne $result.GpuEnginePercent -or $result.CpuPercent -ne [Math]::Round(37.5 / [Environment]::ProcessorCount,3)) {
    throw 'Missing GPU counters, CPU counter reset or process churn mishandled.'
}
'CPU, GPU, memory, handle and process churn fixtures passed.'

$legacy = 'interval_us 4 6000 12000 12000 12000 30000'
$full = @"
$legacy
render_us 4 1200 2400 2400 2400 6000
between_us 4 4800 9600 9600 9600 23999
variation_us 0 1
"@
$pacing = Get-RimePacing $legacy
if ($pacing.Mean -ne 133.33 -or $null -ne $pacing.Render -or $pacing.Interval.Count -ne 4) {
    throw 'Legacy motion probe parsing failed.'
}
$pacing = Get-RimePacing $full
if ($pacing.Render.P95 -ne 2400 -or $pacing.Between.Total -ne 23999 -or
    $pacing.Interval.Above1p5Median -ne 1 -or $pacing.Interval.MedianAbsoluteDeviation -ne 0) {
    throw 'Motion stage parsing failed.'
}
foreach ($bad in ($full.Replace('render_us 4','render_us 3')), ($full.Replace('23999','27000')), "$full`n$legacy") {
    $rejected = $false
    try { $null = Get-RimePacing $bad } catch { $rejected = $true }
    if (!$rejected) {throw 'Expected an invalid motion report to be rejected.'}
}
'Motion probe fixtures passed.'

$reports = foreach ($data in $pacing,(Get-RimePacing ($full.Replace('variation_us 0 1','variation_us 40 0')))) {
    [pscustomobject]@{Folder='test';IntervalMicroseconds=$data.Interval;RenderMicroseconds=$data.Render;Mean=$data.Mean}
}
$summary = Get-RimeMotionSummary $reports
if ($summary.Frames -ne 8 -or $summary.Above1p5Median -ne 1 -or $summary.LongIntervalPercent -ne 12.5 -or
    $summary.MeanRenderP95ms -ne 2.4 -or $summary.MeanMadUs -ne 20 -or $summary.MeanP95ms -ne 12) {
    throw 'Frame pacing aggregation failed.'
}
$old = Get-RimePacing $legacy
$summary = Get-RimeMotionSummary @([pscustomobject]@{Folder='old';IntervalMicroseconds=$old.Interval;Mean=$old.Mean})
if ($summary.Frames -ne 4 -or $null -ne $summary.MeanRenderP95ms -or $null -ne $summary.LongIntervalPercent) {
    throw 'Unreported stages must remain empty.'
}
'Motion summary fixtures passed.'
