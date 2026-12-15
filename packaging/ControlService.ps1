#Requires -Version 7.2
# Read-only. Installation, maintenance and removal belong to the MSI.
[CmdletBinding()]
param(
    [ValidateSet('Plan','Verify')][string]$Action = 'Plan',
    [ValidatePattern('^[a-zA-Z0-9_-]+$')][string]$BuildFolder = 'native'
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or ![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell 7 on Windows.' }
$root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'RimePilot'
$owner = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
[xml]$package = Get-Content -Raw -LiteralPath "$PSScriptRoot\RimePilot.wxs"
$install = $package.SelectSingleNode("//*[local-name()='ServiceInstall']")
if ($install.Name -ne 'RimePilotControl' -or $install.Start -ne 'demand') { throw 'Expected an on-demand service.' }
$registered = Get-CimInstance Win32_Service -Filter "Name='RimePilotControl'" -Property PathName,State,StartMode,StartName
$binary = '"{0}" --owner {1}' -f (Join-Path $root 'RimePilotService.exe'),$owner
$privileges = @($install.ServiceConfig.RequiredPrivilege)
$access = $install.PermissionEx.Sddl.Replace('<[%USERDOMAIN]\[%USERNAME]>',$owner)
$descriptor = [Security.AccessControl.RawSecurityDescriptor]::new($access)
$source = "$PSScriptRoot\..\target\$BuildFolder\release"
if ($Action -eq 'Verify') {
    # Win32_Service can redact configuration for the non-admin owner even
    # when SCM grants query and start access. Check both stores explicitly.
    $key = 'HKLM:\SYSTEM\CurrentControlSet\Services\RimePilotControl'
    $config = Get-ItemProperty -LiteralPath $key
    $assigned = Get-ItemPropertyValue -LiteralPath 'HKLM:\Software\RimePilot\Setup' -Name Owner
    if (!$registered -or $config.ImagePath -cne $binary -or $config.Start -ne 3 -or $config.Type -ne 16 -or
        $assigned -ne $owner -or $config.ObjectName -ne 'LocalSystem') {
        throw 'Check the protected installation and installing account.'
    }
    if (!('PilotServiceAccess' -as [type])) {
        Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class PilotServiceAccess {
    [DllImport("advapi32.dll",CharSet=CharSet.Unicode)]
    static extern IntPtr OpenSCManager(string host,string db,uint rights);
    [DllImport("advapi32.dll",CharSet=CharSet.Unicode)]
    static extern IntPtr OpenService(IntPtr manager,string name,uint rights);
    [DllImport("advapi32.dll")]
    static extern bool CloseServiceHandle(IntPtr handle);
    public static bool CanOpen(uint rights) {
        var manager = OpenSCManager(null,null,1);
        if (manager == IntPtr.Zero) return false;
        try {
            var service = OpenService(manager,"RimePilotControl",rights);
            if (service == IntPtr.Zero) return false;
            CloseServiceHandle(service);
            return true;
        } finally { CloseServiceHandle(manager); }
    }
}
"@
    }
    if (![PilotServiceAccess]::CanOpen(0x15)) { throw 'The installing user cannot query and start the service.' }
    $identity = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    if (!$identity.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        foreach ($right in 2,32,65536,262144,524288) {
            if ([PilotServiceAccess]::CanOpen($right)) { throw "Unexpected service management right $right." }
        }
    }
    $actual = Get-ItemPropertyValue -LiteralPath $key -Name RequiredPrivileges
    if (Compare-Object $actual $privileges) { throw 'Service privilege configuration mismatch.' }
    $source = $root
    $app = Get-Item -LiteralPath "$root\RimePilot.exe"
    $service = Get-Item -LiteralPath "$root\RimePilotService.exe"
    if (!$app.VersionInfo.ProductVersion -or $app.VersionInfo.ProductVersion -ne $service.VersionInfo.ProductVersion) {
        throw 'Dashboard and service versions differ.'
    }
}
[pscustomobject]@{
    Destination=$root; Service=$install.Name; Registered=[bool]$registered; State=$registered.State
    Startup='Manual'; UserRights=$descriptor.DiscretionaryAcl[2].AccessMask
    RequiredPrivileges=($privileges -join '/')
    AppHash=(Get-FileHash -LiteralPath "$source\RimePilot.exe").Hash
    ServiceHash=(Get-FileHash -LiteralPath "$source\RimePilotService.exe").Hash
}
