# Run the real dashboard with a temporary inspection profile, without a tray or registry writes.
param([ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'slint')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/bench.ps1"
$exe = (Resolve-Path "$PSScriptRoot/../../target/$BuildFolder/release/rimepilot-slint.exe").Path
$folder = Join-Path ([IO.Path]::GetTempPath()) ("RimePilot-layout-" + [Guid]::NewGuid().ToString('N'))
$profileDir = Join-Path $folder 'RustyPredator'
$layout = Join-Path $profileDir 'slint-window-inspect-v1.txt'
$null = New-Item -ItemType Directory -Path $profileDir
function Test-WindowRoundTrip([bool]$quick, [bool]$park = $false) {
    $spec = [Diagnostics.ProcessStartInfo]::new($exe)
    $spec.Arguments = '--dashboard --managed --inspect --light'
    if ($park) { $spec.Arguments = '--dashboard --managed --inspect --tray-ready --minimize-tray --smooth' }
    if ($quick) { $spec.Arguments += ' --quick' }
    $spec.Environment['APPDATA'] = $folder
    $spec.UseShellExecute = $false
    $spec.RedirectStandardInput = $true
    $spec.RedirectStandardOutput = $true
    $app = [Diagnostics.Process]::Start($spec)
    try {
        $drain = $app.StandardOutput.ReadToEndAsync()
        for ($i=0; $i -lt 100; $i++) {
            $app.Refresh()
            if ($app.HasExited -or ($app.MainWindowHandle -ne [IntPtr]::Zero -and $app.MainWindowTitle -eq 'RimePilot • Slint')) {break}
            Start-Sleep -Milliseconds 80
        }
        if ($app.HasExited -or $app.MainWindowHandle -eq [IntPtr]::Zero) {throw 'Inspection window unavailable'}
        Start-Sleep -Milliseconds 650
        if (!$quick) {
            $hwnd = $app.MainWindowHandle
            $rect = New-Object RimeBench+Bounds
            if (![RimeBench]::GetWindowRect($hwnd,[ref]$rect)) {throw 'No dashboard bounds'}
            $scale = [RimeBench]::GetDpiForSystem() / 96.0
            $point = ([int](26 * $scale) -shl 16) -bor [int]($rect.right - $rect.x - 112 * $scale)
            Write-Verbose "Clicking minimize on $($app.Id) at $point (scale $scale, width $($rect.right-$rect.x), park $park)"
            # Send one contiguous input sequence. A physical mouse move between
            # the injected move and release can redirect the click in winit.
            foreach ($m in 512,513,514) {
                if (![RimeBench]::PostMessageW($hwnd,$m,[int]($m -eq 513),$point)) {throw 'Title click failed'}
            }
            if ($park) {
                if (!$app.WaitForExit(5000) -or $app.ExitCode -ne 63) {throw 'Expected renderer parking on minimize'}
                return (Get-Content -LiteralPath $layout -Raw).Trim()
            }
            Wait-RimeMinimizeState $hwnd $true
            $app.StandardInput.Write('s')
            $app.StandardInput.Flush()
            Wait-RimeMinimizeState $hwnd $false
            Start-Sleep -Milliseconds 300
        }
        $app.StandardInput.Write('q')
        $app.StandardInput.Flush()
        if (!$app.WaitForExit(8000) -or $app.ExitCode) {throw 'Window test exit failed'}
    } finally {
        $app.StandardInput.Dispose()
        # On an assertion failure EOF still saves the inspection layout.
        # Let that write finish before removing the temporary profile.
        if (!$app.HasExited) { $null = $app.WaitForExit(8000) }
        $app.Dispose()
    }
    (Get-Content -LiteralPath $layout -Raw).Trim()
}
try {
    Set-Content -LiteralPath $layout -Value '70 60 880 610 0' -NoNewline
    $normal = Test-WindowRoundTrip $false
    $values = $normal.Split(' ')
    if ($values.Count -ne 5 -or $values[4] -ne '0' -or
        [Math]::Abs([int]$values[0]-70) -gt 2 -or [Math]::Abs([int]$values[1]-60) -gt 2 -or
        [Math]::Abs([int]$values[2]-880) -gt 2 -or [Math]::Abs([int]$values[3]-610) -gt 2) {
        throw "Unexpected normal placement $normal"
    }
    if ((Test-WindowRoundTrip $false $true) -ne $normal) { throw 'Parking overwrote dashboard placement' }
    if ((Test-WindowRoundTrip $true) -ne $normal) { throw 'Panel overwrote dashboard placement' }
    Set-Content -LiteralPath $layout -Value '70 60 880 610 1' -NoNewline
    $maximum = Test-WindowRoundTrip $false
    if (!$maximum.EndsWith(' 1')) {throw "Maximized placement lost $maximum"}
    Set-Content -LiteralPath $layout -Value 'off' -NoNewline
    if ((Test-WindowRoundTrip $false) -ne 'off') {throw 'Disabled placement changed'}
    'Window size, position, panel isolation, title bar minimize to taskbar and tray, restore, maximization and opt-out passed.'
} finally {
    if (Test-Path -LiteralPath $layout) {Remove-Item -LiteralPath $layout}
    [IO.Directory]::Delete($profileDir)
    [IO.Directory]::Delete($folder)
}
