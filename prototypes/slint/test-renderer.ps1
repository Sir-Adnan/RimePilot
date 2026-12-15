# PowerShell 7. Isolate the backend from UI and monitoring in a disposable process.
param([ValidateRange(3,120)][int]$Seconds = 12, [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'slint')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
$exe = (Resolve-Path "$PSScriptRoot/../../target/$BuildFolder/release/rimepilot-slint.exe").Path
$hash = (Get-FileHash -LiteralPath $exe).Hash
foreach ($role in 'Blank','Dashboard','Quick') {
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.Arguments = '--dashboard --managed --theme=6 --smooth --tray-ready --inspect --benchmark'
    if ($role -eq 'Blank') { $start.Arguments += ' --render-probe' }
    if ($role -eq 'Quick') { $start.Arguments += ' --quick' }
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $child = [Diagnostics.Process]::Start($start)
    try {
        $drain = $child.StandardOutput.ReadToEndAsync()
        $check = {
            param($sample)
            $child.Refresh()
            $hwnd = $child.MainWindowHandle
            if ($sample.Cpu.Count -ne 1 -or !$hwnd -or [RimeBench]::IsIconic($hwnd)) {
                throw 'Expected a single visible renderer.'
            }
        }
        $measurement = Measure-RimeInterval $child $Seconds $check
        [pscustomobject]@{
            Role=$role
            BuildSha256=$hash
            Measurement=$measurement
        }
    } finally {
        if (!$child.HasExited) {
            $child.StandardInput.Write('q')
            $child.StandardInput.Flush()
            if (!$child.WaitForExit(10000)) {throw 'Failed to quit renderer'}
        }
        $exit = $child.ExitCode
        $child.Dispose()
        if ($exit) {throw "Renderer failed with exit code $exit"}
    }
}
