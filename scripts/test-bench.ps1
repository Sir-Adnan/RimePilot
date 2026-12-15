# Pure counter fixtures. Requires no graphics context or dashboard.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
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
