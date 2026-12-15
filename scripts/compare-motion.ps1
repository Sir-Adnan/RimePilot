#Requires -Version 7.2
# Compare two release directories on the same display in counterbalanced order.
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Baseline,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Candidate = 'native',
    [ValidateRange(5,60)][int]$Seconds = 12,
    [ValidateRange(1,5)][int]$Blocks = 2,
    [switch]$Replay
)
$ErrorActionPreference = 'Stop'
if ($Baseline -eq $Candidate) {throw 'Use different build folders.'}
. "$PSScriptRoot/bench.ps1"
$hashes = @{}
foreach ($folder in $Baseline,$Candidate) {
    $hashes[$folder] = (Get-FileHash -LiteralPath "$PSScriptRoot/../target/$folder/release/RimePilot.exe").Hash
}
if ($hashes[$Baseline] -eq $hashes[$Candidate]) {throw 'Both folders contain the same executable. Rebuild before comparing.'}
$power = $null
$runs = foreach ($block in 1..$Blocks) {
    $order = if ($block % 2) { $Baseline,$Candidate,$Candidate,$Baseline } else { $Candidate,$Baseline,$Baseline,$Candidate }
    foreach ($folder in $order) {
        Write-Verbose "Block $block, $folder"
        $run = & "$PSScriptRoot/test-motion.ps1" -BuildFolder $folder -Seconds $Seconds -Natural -RequireGpuWave -Sweep:(!$Replay) -Replay:$Replay
        if ($hashes[$folder] -ne $run.BuildSha256) {
            throw 'A build changed during comparison.'
        }
        if ($run.IntervalMicroseconds.Total -lt $Seconds * 1e6) {
            throw "Incomplete motion sample in $folder. Repeat the comparison after startup activity settles."
        }
        if ($power -and $power -ne $run.Power) {throw 'Power source changed between runs.'}
        $power = $run.Power
        $run | Add-Member -NotePropertyName Folder -NotePropertyValue $folder -PassThru
    }
}
$summary = foreach ($folder in $Baseline,$Candidate) {
    $group = @($runs | Where-Object Folder -eq $folder)
    Get-RimeMotionSummary $group
}
[pscustomobject]@{ Seconds=$Seconds; Summary=$summary; Runs=$runs }
