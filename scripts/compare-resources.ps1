#Requires -Version 7.2
# Paired, isolated inspection runs. No service, settings changes or live control.
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Baseline,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$Candidate = 'native',
    [ValidateSet('Tray','Open','Covered','Minimized','Quick')][string[]]$States = @('Tray','Open','Covered'),
    [ValidateRange(5,3600)][int]$Seconds = 30,
    [ValidateRange(1,10)][int]$Rounds = 2,
    [switch]$Raw
)
$ErrorActionPreference = 'Stop'
$hashes = @{}
foreach ($folder in $Baseline,$Candidate) {
    $hashes[$folder] = (Get-FileHash -LiteralPath "$PSScriptRoot/../target/$folder/release/RimePilot.exe").Hash
}
if ($hashes[$Baseline] -eq $hashes[$Candidate]) { throw 'Use two distinct release binaries.' }
$power = $null
$runs = foreach ($state in $States) {
    foreach ($round in 1..$Rounds) {
        $order = if ($round % 2) { $Baseline,$Candidate } else { $Candidate,$Baseline }
        foreach ($folder in $order) {
            Write-Verbose "Round $round, $folder, $state"
            $run = & "$PSScriptRoot/validate.ps1" -BuildFolder $folder -Motion Smooth -State $state -Seconds $Seconds -Raw:$Raw
            if ($run.BuildSha256 -ne $hashes[$folder]) { throw 'Executable changed during comparison.' }
            $sources = @($run.Measurement.PowerSources)
            if ($sources.Count -ne 1 -or $sources[0] -notin 'AC','Battery' -or ($power -and $sources[0] -ne $power)) {
                throw 'A stable, known power source is required across runs.'
            }
            $power = $sources[0]
            [pscustomobject]@{ Folder=$folder; Round=$round; State=$state; Result=$run }
        }
    }
}
$summary = foreach ($state in $States) {
    foreach ($folder in $Baseline,$Candidate) {
        $group = @($runs | Where-Object { $_.Folder -eq $folder -and $_.State -eq $state })
        $data = $group.Result.Measurement
        $gpu = @($data.GpuEnginePercent | Where-Object { $null -ne $_ })
        [pscustomobject]@{
            State=$state
            Folder=$folder
            Runs=$group.Count
            CpuPercent=[Math]::Round(($data.CpuPercent | Measure-Object -Average).Average,3)
            GpuEnginePercent=if ($gpu.Count -eq $group.Count) { [Math]::Round(($gpu | Measure-Object -Average).Average,3) }
            MeanPrivateMiB=[Math]::Round(($data.MeanPrivateMiB | Measure-Object -Average).Average,2)
            PeakCommitMiB=($data.PeakCommitMiB | Measure-Object -Maximum).Maximum
            MaxHandleDelta=($data.DeltaHandles | Measure-Object -Maximum).Maximum
        }
    }
}
[pscustomobject]@{ Power=$power; Seconds=$Seconds; Summary=$summary; Runs=$runs }
