# Windows PowerShell 5.1 or later. Run manually after reviewing the machine-wide change.
[CmdletBinding(SupportsShouldProcess)]
param([ValidateSet('Status','Enable','Disable')][string]$Action = 'Status')
$ErrorActionPreference = 'Stop'
$layout = 'HKLM:\SYSTEM\CurrentControlSet\Control\Keyboard Layout'
$appKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\AppKey\17'
$launcher = Join-Path $env:LOCALAPPDATA 'RimePilot\PT515-51.lnk'
$exe = Join-Path $PSScriptRoot 'RimePilot.exe'
$entry = [Convert]::ToUInt32('E075E06B',16)

function Read-ButtonMap([byte[]]$Bytes) {
    if ($null -eq $Bytes) { return }
    if ($Bytes.Length -lt 16 -or [BitConverter]::ToUInt64($Bytes,0) -ne 0 -or
        12 + 4L * [BitConverter]::ToUInt32($Bytes,8) -ne $Bytes.Length -or
        [BitConverter]::ToUInt32($Bytes,$Bytes.Length-4) -ne 0) { throw 'Invalid keyboard map. Nothing changed.' }
    for ($i=12; $i -lt $Bytes.Length-4; $i+=4) {
        $value = [BitConverter]::ToUInt32($Bytes,$i)
        if (!$value) { throw 'Unexpected keyboard terminator.' }
        $value
    }
}
function ConvertTo-ButtonMap([uint32[]]$Entries) {
    $data = New-Object byte[] (16+4*$Entries.Count)
    [BitConverter]::GetBytes([uint32](1+$Entries.Count)).CopyTo($data,8)
    for ($i=0; $i -lt $Entries.Count; $i++) {
        [BitConverter]::GetBytes($Entries[$i]).CopyTo($data,12+4*$i)
    }
    return ,$data
}
function Set-ButtonMap([uint32[]]$Entries) {
    if ($Entries.Count) {
        New-ItemProperty -LiteralPath $layout -Name 'Scancode Map' -Value (ConvertTo-ButtonMap $Entries) -PropertyType Binary -Force | Out-Null
    } else {
        Remove-ItemProperty -LiteralPath $layout -Name 'Scancode Map'
    }
}

$pc = Get-CimInstance Win32_ComputerSystem
if ($pc.Manufacturer.Trim() -notin 'Acer','Acer Inc.','Acer Incorporated' -or
    $pc.Model.Trim() -notin 'Predator PT515-51','PT515-51') { throw 'Only Acer PT515-51 is supported.' }
$entries = @(Read-ButtonMap (Get-ItemProperty -LiteralPath $layout).'Scancode Map')
$binding = if (Test-Path -LiteralPath $appKey) { Get-Item -LiteralPath $appKey }
$owner = $binding -and $binding.GetValue('ShellExecute') -eq $launcher -and $binding.GetValue('RimePilotKey') -eq 'PT515-51'
$existing = @($entries | Where-Object { ($_ -shr 16) -eq 0xE075 })
if ($Action -eq 'Status') {
    [PSCustomObject]@{ Model=$pc.Model; Mapped=($entry -in $entries); Launcher=[bool]$owner; AppKeyInUse=[bool]$binding }
    return
}
if (!$PSCmdlet.ShouldProcess('All Windows users (E0 75 remap), current user (Launch App 1)', $Action)) { return }
$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (!$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Requires an administrator terminal under the same Windows account.' }
if ($Action -eq 'Enable') {
    if ($binding -or $existing.Count -or (Test-Path -LiteralPath $launcher)) { throw 'An existing shortcut or mapping is present. Nothing changed.' }
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Run this script next to RimePilot.exe.' }
    New-Item -ItemType Directory -Force -Path (Split-Path $launcher) | Out-Null
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($launcher)
    $shortcut.TargetPath = $exe
    $shortcut.Arguments = '--toggle'
    $shortcut.WorkingDirectory = $PSScriptRoot
    $shortcut.Save()
    $created = $false
    try {
        $parent = Split-Path $appKey
        if (!(Test-Path -LiteralPath $parent)) { New-Item -Path $parent | Out-Null }
        New-Item -Path $appKey | Out-Null
        $created = $true
        New-ItemProperty -LiteralPath $appKey -Name RimePilotKey -Value PT515-51 | Out-Null
        New-ItemProperty -LiteralPath $appKey -Name ShellExecute -Value $launcher | Out-Null
        Set-ButtonMap ($entries + $entry)
    } catch {
        if ($created) { Remove-Item -LiteralPath $appKey }
        Remove-Item -LiteralPath $launcher
        throw
    }
} else {
    if (!$owner -or $existing.Count -ne 1 -or $existing[0] -ne $entry) { throw 'The RimePilot binding was not found or was changed. Nothing removed.' }
    Set-ButtonMap @($entries | Where-Object { $_ -ne $entry })
    if (Test-Path -LiteralPath $launcher) { Remove-Item -LiteralPath $launcher }
    Remove-ItemProperty -LiteralPath $appKey -Name ShellExecute,RimePilotKey
    $binding = Get-Item -LiteralPath $appKey
    if (!$binding.ValueCount -and !$binding.SubKeyCount) { Remove-Item -LiteralPath $appKey }
}
Write-Output 'Restart Windows to apply the keyboard map.'
