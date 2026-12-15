#Requires -Version 7.2
# Run only disposable dashboards. This test process is the entire fake host.
# Never starts a broker, opens a control session or accepts a hardware edit.
param([ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder='native')
$ErrorActionPreference='Stop'
$exe=(Resolve-Path "$PSScriptRoot\..\target\$BuildFolder\release\RimePilot.exe").Path
$device = & $exe --identify | ConvertFrom-Json
if ($device.profileId -ne 'acer-pt515-51') {
    'Skipping the device-gated dashboard fixture on this model.'
    return
}
function Send-TestView([string]$Json) {
    $payload=[Text.Encoding]::UTF8.GetBytes($Json)
    $writer.Write([byte]254)
    $writer.Write([uint16]$payload.Length)
    $writer.Write($payload)
    $writer.Flush()
}
function Read-TestFrame {
    $length=$reader.ReadUInt16()
    if (!$length -or $length -gt 32768) {throw 'Bad frame length'}
    $bytes=$reader.ReadBytes($length)
    if ($bytes.Length -ne $length) {throw 'Incomplete frame'}
    [Text.Encoding]::UTF8.GetString($bytes)
}
$root=Join-Path (Split-Path $exe) "../test-reattach-$([guid]::NewGuid())"
$null=New-Item -ItemType Directory -Path "$root/RimePilot"
Set-Content -LiteralPath "$root/RimePilot/desktop-setup-v1" -Value 1
$previous=$null
foreach ($view in '','--quick --fa') {
    $start=[Diagnostics.ProcessStartInfo]::new($exe,"--dashboard --managed --reattach --tray-ready --smooth $view")
    $start.UseShellExecute=$false
    $start.Environment['APPDATA']=[IO.Path]::GetFullPath($root)
    $start.RedirectStandardInput=$true
    $start.RedirectStandardOutput=$true
    $pilot=[Diagnostics.Process]::Start($start)
    try {
        $writer=[IO.BinaryWriter]::new($pilot.StandardInput.BaseStream)
        $reader=[IO.BinaryReader]::new($pilot.StandardOutput.BaseStream)
        if ($previous) {Send-TestView $previous}
        Send-TestView '{"snapshot":true,"caps":{"balanced":true},"state":{"mode":"balanced","smart":true},"rules":"{\"version\":2,\"games\":[],\"threshold\":85,\"battery\":true}","matched":-1,"keys":true,"busy":false}'
        Send-TestView '{"samples":[62,49,46,3000,3500,3500],"duty":[30,35,35],"allowed":false}'
        for ($i=0;$i -lt 100;$i++) {
            Start-Sleep -Milliseconds 80
            $pilot.Refresh()
            if ($pilot.HasExited -or $pilot.MainWindowHandle) {break}
        }
        if (!$pilot.MainWindowHandle) {throw 'No test window'}
        Start-Sleep -Milliseconds 850
        $writer.Write([byte][char]'h')
        $writer.Flush()
        if (!$pilot.WaitForExit(9000) -or $pilot.ExitCode -ne 63) {throw 'Renderer failed to park'}
        $samples=0
        do {
            $code=$reader.ReadUInt16()
            if ($code -eq 65533) {
                if ((Read-TestFrame) -cne '["sample",null]') {throw 'Unexpected request during attachment'}
                $samples++
            } elseif ($code -eq 65532) {
                $previous=Read-TestFrame
                break
            } elseif ($code -ge 512) {throw "Unexpected code $code"}
        } while ($true)
        if (!$samples -or $reader.BaseStream.ReadByte() -ne -1) {throw 'Missing samples or trailing bytes'}
        $data=$previous | ConvertFrom-Json
        $count=if ($view) {2} else {1}
        if ($data.charts[0].Count -lt $count -or $data.charts[1].Count -lt $count) {throw "Lost chart history $previous"}
        $verified=@($data.charts[1] | Where-Object { $_[2][0] -eq 62 -and $_[2][1] -eq 49 })
        if ($verified.Count -ne $count) {throw "Missing fixture reading $previous"}
    } finally {
        if (!$pilot.HasExited) {
            $pilot.StandardInput.Close()
            if (!$pilot.WaitForExit(9000)) {Write-Warning "Test window still active $($pilot.Id)"}
        }
        $pilot.Dispose()
    }
}
'Simulated dashboard and Quick panel reattachment passed, with chart history and no edits or new activation.'
