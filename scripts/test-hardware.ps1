#Requires -Version 7.2
# Only -ReadSensors can request Windows approval. Neither path opens a control session.
[CmdletBinding(DefaultParameterSetName='Sensors')]
param(
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'native',
    [Parameter(ParameterSetName='Sensors')][switch]$ReadSensors,
    [Parameter(ParameterSetName='Compatibility',Mandatory)][switch]$Compatibility
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
$exe = Join-Path $root "target\$BuildFolder\release\RimePilot.exe"
$sha = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
$start = [Diagnostics.ProcessStartInfo]::new($exe)
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.ArgumentList.Add($(if ($Compatibility) { '--compatibility' } else { '--validate-hardware' }))
if ($ReadSensors) { $start.ArgumentList.Add('--read-sensors') }
$reader = if ($ReadSensors) { 'sensors' } else { 'standard' }
$started = [DateTime]::UtcNow
$child = [Diagnostics.Process]::Start($start)
try {
    $output = $child.StandardOutput.ReadToEndAsync()
    if (!$child.WaitForExit($(if ($ReadSensors) { 210000 } else { 30000 }))) {
        throw 'No response from hardware validation.'
    }
    $report = $output.GetAwaiter().GetResult() | ConvertFrom-Json
    if ($Compatibility) {
        if ($child.ExitCode -ne 0 -or $report.schema -ne 1 -or !$report.probe -or
            $report.match -cnotin 'exact','family','unknown' -or $null -eq $report.features -or
            (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -cne $sha) {
            throw 'Invalid compatibility report. Use a standard Windows account and a current build.'
        }
        # Return the same small, reviewed field set as the desktop. No validation envelope.
        $report | Select-Object schema,version,match,series,profile,probe,features | ConvertTo-Json -Depth 5
        return
    }
    if ($report.schema -ne 1 -or $report.readOnly -ne $true -or $report.writesTested -ne $false -or
        $report.reader -cne $reader -or !$report.status -or $child.ExitCode -notin 0,2 -or
        (($report.status -ceq 'readings-ok') -ne ($child.ExitCode -eq 0))) {
        throw 'Unexpected validation response. Check the build and run from a standard account.'
    }
    if ($child.ExitCode -eq 0 -and ($report.profile -cne 'acer-pt515-51' -or
            $report.fanSlotMask -ne 25 -or $report.samples.Count -ne 3)) {
        throw 'Incomplete evidence for a successful PT515-51 sensor check.'
    }
    if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -cne $sha) {
        throw 'The executable changed during the check.'
    }
    [pscustomobject]@{
        startedUtc = $started.ToString('o')
        sha256 = $sha
        exitCode = $child.ExitCode
        result = $report
    } | ConvertTo-Json -Depth 6
} finally {
    $child.Dispose()
}
