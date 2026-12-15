# PowerShell 7, interactive desktop. Does not enable hardware control.
param(
    [ValidateSet('FemtoVG','Skia','WebView2')][string[]]$Renderer = @('FemtoVG','Skia','WebView2'),
    [ValidateRange(3,300)][int]$Seconds = 20,
    [switch]$Light,
    [switch]$Standard
)
$ErrorActionPreference = 'Stop'
if ($Light -and $Standard) { throw 'Select only one motion level.' }
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
# Only the WebView2 comparison can reuse another dashboard’s browser process.
if (($Renderer -contains 'WebView2') -and (Get-Process -Name RimePilot -ErrorAction SilentlyContinue)) {
    throw 'Close existing dashboards first to avoid sharing WebView2 processes.'
}
. "$PSScriptRoot/bench.ps1"

foreach ($name in $Renderer) {
    $web = $name -eq 'WebView2'
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = !$web
    $start.RedirectStandardOutput = !$web
    $start.FileName = if ($web) { "$root\target\release\RimePilot.exe" } else { "$root\target\slint\release\rimepilot-slint.exe" }
    $start.Arguments = if ($web) { '--inspect' } else { "--benchmark --$name".ToLowerInvariant() }
    if (!$web -and $Light) { $start.Arguments += " --light" }
    if (!$web -and $Standard) { $start.Arguments += " --standard" }
    $start.Environment['APPDATA'] = "$root\target\compare\settings"
    $start.Environment['LOCALAPPDATA'] = "$root\target\compare\cache"
    $hwnd = 0
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = [Diagnostics.Process]::Start($start)
    try {
        $hwnd = Wait-RimeWindow $process $true $web
        $startup = $watch.ElapsedMilliseconds
        $open = Measure-RimeInterval $process $Seconds
        Send-RimeAction $process $web $hwnd 'h'
        $null = Wait-RimeWindow $process $false $web
        $tray = Measure-RimeInterval $process $Seconds
        if (!$web -and ($tray.Processes -ne 1 -or $open.Processes -ne 2)) { throw "Unexpected Slint process count" }
        $watch.Restart()
        Send-RimeAction $process $web $hwnd 's'
        $hwnd = Wait-RimeWindow $process $true $web
        $restore = $watch.ElapsedMilliseconds
        Start-Sleep -Seconds 2
        [pscustomobject]@{ Renderer=$name; WindowMs=$startup; ReopenMs=$restore; Open=$open; Tray=$tray }
    } finally {
        if (!$process.HasExited -and ($hwnd -or !$web)) {
            Send-RimeAction $process $web $hwnd 'q'
            if (!$process.WaitForExit(8000)) { throw "Test process $($process.Id) did not exit." }
            if ($process.ExitCode) { throw "Exit $($process.ExitCode)" }
        }
        $process.Dispose()
    }
}
