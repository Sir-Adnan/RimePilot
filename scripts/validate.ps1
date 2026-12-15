# PowerShell 7. A single native monitoring state per run, with no elevation or preference writes.
param(
    [ValidateSet('Idle','Battery','Gaming','Resume')][string]$Scenario = 'Idle',
    [ValidateSet('Open','Minimized','Tray','Quick','Covered')][string]$State = 'Open',
    [ValidateSet('Smooth','Standard','Lite')][string]$Motion = 'Smooth',
    [ValidateRange(3,3600)][int]$Seconds = 90,
    [int]$GameProcessId,
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'native',
    [switch]$Skia,
    [switch]$Raw
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
$root = (Resolve-Path "$PSScriptRoot/..").Path
$source = [RimeBench]::Source()
if ($Scenario -eq 'Battery' -and $source -ne 'Battery') { throw 'Windows must report battery power for this run.' }
if ($Scenario -eq 'Gaming') {
    if ($GameProcessId -le 0) { throw 'Supply the PID of a running game.' }
    $game = Get-Process -Id $GameProcessId
    $null = $game.HasExited
} elseif ($GameProcessId) { throw 'GameProcessId applies only to Gaming.' }
if ($Scenario -eq 'Resume' -and $State -eq 'Tray') { throw 'A parked renderer cannot acknowledge resume.' }

$exe = "$root/target/$BuildFolder/release/RimePilot.exe"
$start = [Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.Arguments = '--benchmark --inspect --theme=6 ' + @{Smooth='--smooth';Standard='--standard';Lite='--light'}[$Motion]
if ($Skia) { $start.Arguments += ' --skia' }
if ($State -eq 'Covered') {
    if ($Scenario -ne 'Idle') {throw 'Covered is a synthetic rendering check only.'}
    $start.Arguments += ' --simulate-cover'
}
if ($State -eq 'Quick') { $start.Arguments += ' --quick' }
if ($State -eq 'Tray') { $start.Arguments += ' --hidden' }
$hash = (Get-FileHash -LiteralPath $exe).Hash
$process = [Diagnostics.Process]::Start($start)
try {
    $hwnd = Wait-RimeWindow $process ($State -ne 'Tray')
    $owner = [uint32]0
    if ($hwnd) {
        $null = [RimeBench]::GetWindowThreadProcessId($hwnd,[ref]$owner)
        if ($State -eq 'Minimized') {
            Set-RimeMinimized $hwnd
        }
    }
    if ($Scenario -eq 'Resume') {
        Write-Host 'Waiting up to 5 minutes for a manual sleep and resume. This script never suspends Windows.'
        $ack = $process.StandardOutput.ReadLineAsync()
        if (!$ack.Wait(300000) -or $ack.Result -ne '-1') { throw 'Dashboard did not confirm a resume notification.' }
        $source = [RimeBench]::Source()
    }
    $check = {
        param($sample)
        if ($sample.Power -ne $source) { throw 'Power source changed during the run.' }
        if ($Scenario -eq 'Gaming' -and $game.HasExited) { throw 'Game process exited during the run.' }
        if (!$sample.Cpu.ContainsKey($process.Id)) { throw 'Host counters unavailable.' }
        if ($State -eq 'Tray') {
            if ($sample.Cpu.Count -ne 1) { throw 'Unexpected renderer during tray test.' }
        } elseif ($sample.Cpu.Count -ne 2 -or !$sample.Cpu.ContainsKey([int]$owner)) {
            throw "Expected host $($process.Id) and renderer $owner. Observed processes $($sample.Cpu.Keys -join ', ')."
        } elseif (![RimeBench]::IsWindowVisible($hwnd)) {
            throw "The $State dashboard became hidden during the run."
        } elseif ([RimeBench]::IsIconic($hwnd) -ne ($State -eq 'Minimized')) {
            throw "The $State dashboard changed its minimized state during the run."
        }
    }
    $measurement = Measure-RimeInterval $process $Seconds $check -Raw:$Raw
    [pscustomobject]@{
        Scenario=$Scenario; State=$State; Motion=$Motion; Renderer=if ($Skia) {'Skia'} else {'FemtoVG'}
        BuildSha256=$hash
        Windows=[Environment]::OSVersion.Version.ToString(); LogicalProcessors=[Environment]::ProcessorCount
        Measurement=$measurement
    }
} finally {
    try {
        if (!$process.HasExited) {
            $process.StandardInput.Write('q')
            $process.StandardInput.Flush()
            if (!$process.WaitForExit(10000)) { throw 'Test host did not exit.' }
        }
        if ($process.ExitCode) { throw "Host exit $($process.ExitCode)" }
    } finally { $process.Dispose() }
}
