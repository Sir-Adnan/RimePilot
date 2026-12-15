# PowerShell 7. Exercise only the dashboard launched by this test host.
param([ValidateRange(0,500)][int]$Cycles = 0, [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'slint')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
function Read-PilotEvent {
    $event = $pilot.StandardOutput.ReadLineAsync()
    if (!$event.Wait(10000) -or $null -eq $event.Result) { throw 'Missing renderer event' }
    [int]$event.Result
}
function Send-PilotRequest([string]$Request) {
    $pilot.StandardInput.Write($Request)
    $pilot.StandardInput.Flush()
}
function Get-PilotChild {
    $childId = Read-PilotEvent
    if ($childId -le 0) { throw 'Missing renderer' }
    $record = Get-CimInstance Win32_Process -Filter "ProcessId=$childId" -Property ParentProcessId,CommandLine
    if ($record.ParentProcessId -ne $pilot.Id) { throw 'Unexpected child owner' }
    @{Process=(Get-Process -Id $childId); Args=$record.CommandLine}
}
function Wait-PilotWindow($child) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        $child.Refresh()
        if ($child.HasExited) { throw 'Renderer exited unexpectedly.' }
        $window = $child.MainWindowHandle
        if ($window -and $child.MainWindowTitle -eq 'RimePilot • Slint') {
            return $window
        }
        Start-Sleep -Milliseconds 20
    } while ($timer.ElapsedMilliseconds -lt 10000)
    throw 'Timeout waiting for test dashboard.'
}
function Wait-PilotLayout($window,[bool]$quick) {
    $bounds=New-Object 'RimeBench+Bounds'
    for ($i=0;$i -lt 100;$i++) {
        if ([RimeBench]::GetWindowRect($window,[ref]$bounds)) {
            $width=$bounds.right-$bounds.x
            $height=$bounds.bottom-$bounds.y
            $dpi=[RimeBench]::GetDpiForWindow($window)/96
            # The caller may receive logical or device pixels.
            foreach ($scale in 1,$dpi) {
                if ($quick -and [Math]::Abs($width-404*$scale) -le 2 -and [Math]::Abs($height-280*$scale) -le 2) {return}
                if (!$quick -and $width -ge 818*$scale -and $height -ge 578*$scale) {return}
            }
        }
        Start-Sleep -Milliseconds 50
    }
    throw "Window layout did not settle. Quick=$quick, size=$width x $height"
}
function Test-PilotCycle([int]$Index) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    Send-PilotRequest 's'
    $child = (Get-PilotChild).Process
    try {
        $window = Wait-PilotWindow $child
        $elapsed = $watch.ElapsedMilliseconds
        Set-RimeMinimized $window
        Send-PilotRequest 's'
        Wait-RimeMinimizeState $window $false
        if ($Index % 2) {
            if (!$child.CloseMainWindow()) { throw 'Close failed.' }
        } else { Send-PilotRequest 'h' }
        if ((Read-PilotEvent) -ne 0 -or !$child.WaitForExit(2000)) { throw 'Child remained after parking.' }
        $sample = Get-RimeSample $pilot
        if ($sample.Cpu.Count -ne 1 -or !$sample.Cpu.ContainsKey($pilot.Id)) { throw 'Unexpected parked process group.' }
        [pscustomobject]@{
            Cycle=$Index; OpenMs=$elapsed; Handles=$sample.Handles
            PrivateMiB=[Math]::Round($sample.Private,3)
            CommitMiB=[Math]::Round($sample.Commit,3)
        }
    } finally { $child.Dispose() }
}
$start = [Diagnostics.ProcessStartInfo]::new()
$start.FileName = "$PSScriptRoot\..\..\target\$BuildFolder\release\rimepilot-slint.exe"
$start.Arguments = '--hidden --benchmark --close-tray --light --5m --fa --theme=1'
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$pilot = [Diagnostics.Process]::Start($start)
try {
    if ((Read-PilotEvent) -ne 0) { throw 'Expected tray-only launch' }
    Send-PilotRequest 's'
    $first = Get-PilotChild
    if (!$first.Args.Contains('--close-tray')) { throw 'Missing Close to tray' }
    $null = Wait-PilotWindow $first.Process
    if (![RimeBench]::SimulateResume($pilot.Id) -or (Read-PilotEvent) -ne -1) { throw 'Resume notification failed.' }
    # Deliver an ordinary close request to this exact child. Pointer input is
    # tested via Slint's own event dispatcher and does not depend on desktop focus.
    if (!$first.Process.CloseMainWindow()) { throw 'Could not request close to tray' }
    if ((Read-PilotEvent) -ne 0 -or !$first.Process.WaitForExit(2000)) { throw 'Renderer still resident' }
    $first.Process.Dispose()
    Send-PilotRequest 'p'
    $panel = Get-PilotChild
    if (!$panel.Args.Contains('--quick')) {throw 'Expected direct panel launch'}
    $window = Wait-PilotWindow $panel.Process
    Wait-PilotLayout $window $true
    Send-PilotRequest 's'
    Wait-PilotLayout $window $false
    Start-Sleep -Milliseconds 250
    Send-PilotRequest 'p'
    Wait-PilotLayout $window $true
    Send-PilotRequest 'h'
    if ((Read-PilotEvent) -ne 0 -or !$panel.Process.WaitForExit(2000)) {throw 'Panel still resident'}
    $panel.Process.Dispose()
    $series = for ($i=1; $i -le $Cycles; $i++) { Test-PilotCycle $i }
    Send-PilotRequest 's'
    $second = Get-PilotChild
    foreach ($arg in '--light','--fa','--5m','--inspect','--theme=1') {
        if (!$second.Args.Contains($arg)) { throw "Lost preference $arg" }
    }
    Send-PilotRequest 'hs'
    if ((Read-PilotEvent) -ne 0 -or !$second.Process.WaitForExit(2000)) { throw 'Rapid hide failed' }
    $second.Process.Dispose()
    $third = Get-PilotChild
    Send-PilotRequest 'q'
    if (!$pilot.WaitForExit(10000) -or $pilot.ExitCode -ne 0 -or !$third.Process.WaitForExit(2000)) {
        throw 'Exit failed'
    }
    $third.Process.Dispose()
    if ($Cycles) {
        $times = @($series.OpenMs | Sort-Object)
        [pscustomobject]@{
            Cycles=$Cycles
            MedianOpenMs=$times[[Math]::Ceiling($Cycles * 0.5) - 1]
            P95OpenMs=$times[[Math]::Ceiling($Cycles * 0.95) - 1]
            DeltaHandles=$series[-1].Handles - $series[0].Handles
            DeltaCommitMiB=[Math]::Round($series[-1].CommitMiB - $series[0].CommitMiB,3)
            DeltaPrivateMiB=[Math]::Round($series[-1].PrivateMiB - $series[0].PrivateMiB,3)
            Series=@($series)
        }
    } else { 'Tray startup, Quick panel, simulated resume, UI hide, preferences, rapid reopen and exit passed.' }
} finally {
    if (!$pilot.HasExited) {
        $pilot.StandardInput.Close()
        if (!$pilot.WaitForExit(10000)) { Write-Warning "Test host still active: $($pilot.Id)" }
    }
    $pilot.Dispose()
}
