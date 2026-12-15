# Installation

## Upgrading to 0.3.5

The [0.3.5 installer](releases/v0.3.5.md) upgrades a machine-wide 0.3.4 installation in place. Back up `%APPDATA%\RimePilot`, end control and exit the tray before running the new MSI under the original installing account. Keep **Windows service** selected for sign-in control. The installer does not enable AutoPilot. Check the saved startup choice separately. A different MSI with the same version requires uninstalling the local candidate first.

When the MSI recognizes a machine-wide upgrade it opens the standard **Welcome** dialog and migrates the installed features. Use **Next** and keep the existing feature selections. The bilingual checkboxes appear on a clean installation.

## Clean setup and older per-user installs

1. For the one-time move from a per-user installation, disable **Start at sign-in**, undo any optional button remap, end control and exit the tray. Back up `%APPDATA%\RimePilot`. Remove the earlier per-user MSI in Windows Settings → Apps before continuing. Windows Installer [cannot perform a major upgrade across installation contexts](https://learn.microsoft.com/en-us/windows/win32/msi/major-upgrades). The new MSI checks for the current user's earlier installer entry.
2. Run the verified x64 MSI from your normal account and approve installation. Full setup defaults to the dashboard, Start menu, shared desktop shortcut and demand-start Windows service. Either optional feature can be omitted. The target is `%ProgramFiles%\RimePilot`. Select English or Persian on the first setup screen. This supplies a default for users without saved language preferences. Progress, maintenance and completion screens remain in English. Setup does not remap keys, change startup preferences or start control.
3. Open the installed app normally. Check **System** and [Settings → Control access](windows-service.md). Only the installing account on the active console can request control on the verified model. The ZIP uses a separate same-account UAC prompt for each hardware session. Unsupported devices can still monitor.
4. Before repair, upgrade or removal, end control and exit the tray. Before removal, disable **Start at sign-in** in each account that enabled it. Removing the MSI removes its service and shortcuts. Keep profiles in AppData. Uninstall a local test build before installing a final build with the same version.

## Requirements

RimePilot 0.3.5 targets x64 Windows 10 and 11. The native Slint desktop uses the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe) and a working graphics driver. If OpenGL is unavailable, try `RimePilot.exe --skia` for Direct3D.

[Check model support](device-support.md) before enabling hardware control. Only the exact Acer Predator PT515-51 profile can request gaming control. [Charge limits](battery-care.md#firmware-limit) require a separate check on eligible models.

## Install

1. Download the [Windows installer](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.5/RimePilot-0.3.5-x64.msi) or the [portable ZIP](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.5/RimePilot-0.3.5-x64.zip) and [SHA256SUMS.txt](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.5/SHA256SUMS.txt).
2. In your downloads folder run `Get-FileHash .\RimePilot-0.3.5-x64.msi` or change the extension to `.zip`. Compare the SHA-256 with the corresponding entry. This release is unsigned. Hashes check file integrity against the release. They cannot establish publisher identity. Windows may show an unknown publisher warning.
3. Run the MSI as the intended user, then open RimePilot from Start. For portable use, extract the ZIP to a trusted location, keep `RimePilot.portable` alongside `RimePilot.exe` and open the executable normally. Exit any other copy from the tray first. Both builds keep preferences in your user profile.

## Coming from PredatorSense

Close competing hardware utilities and disable their automatic launch before using control. The conflict scan may miss services or unfamiliar versions. Keep one controller active at a time. An optional [PredatorSense key](predatorsense-button.md) setting is available on PT515-51. The MSI does not install a key remap or scheduled task.

## First start

Open normally. Choose language, the profile for this session and startup behavior on [first run](windows-service.md#first-run). Quick start in Settings includes motion and tray preferences. Use System to review compatibility. Monitoring works with standard rights. `--inspect` locks hardware controls. **Read sensors** and **Enable full control** are separate, user-approved sessions on supported hardware. The latter can apply saved settings. See [Safe Recovery](safe-recovery.md) for shutdown and interrupted sessions. Hardware writes remain experimental.

## Start at logon

Use **Settings → Control access** for [startup options](windows-service.md#at-windows-sign-in). Select **Tray only** to start without control. The quoted executable path and `--hidden` are written as `RimePilot.Slint` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. An entry pointing elsewhere is preserved. Windows Startup Apps policy can prevent launch. Disable before moving or removing the application.

### Duplicate tray icons

Windows can remember notification settings for previous executable paths, including a portable copy or a development build. A row in Taskbar settings does not show whether that program is running. Check Task Manager → Details → Open file location. The installed tray runs from `%ProgramFiles%\RimePilot`. Its dashboard and the on-demand service can have separate processes.

To show the current icon, drag it from the overflow next to the clock onto the taskbar. Leave old entries off. Keep the portable folder at a stable path. RimePilot does not reset notification preferences for other applications. [Windows notification area](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area)

## Updating

Exit the previous tray instance before upgrading. Keep a backup of the old settings folder until you have checked your [migrated preferences](settings-file.md). If you installed scheduled tasks using older source scripts, use the matching uninstall scripts from that version before enabling sign-in.

**Settings → Check for updates** contacts the public GitHub releases API on demand. A newer stable version enables a second action to download its MSI to `%LOCALAPPDATA%\RimePilot\Updates`. The app checks size and SHA-256 against GitHub metadata before making the file available. Select **Open folder**, exit RimePilot from the tray, then run the installer yourself. Keep the dashboard open until the download finishes. Inspection and benchmark launches omit these controls. Portable users can download the next ZIP manually.

## Rollback

Keep the previous package and a backup of `%APPDATA%\RimePilot`. The MSI schedules replacement inside the Windows Installer transaction. A late interruption can leave an extra version registered even if files were restored. If that happens, check Installed apps and remove the incomplete version before reinstalling your backup. After a successful upgrade, to revert manually, exit the app, uninstall the newer package, reinstall the previous verified MSI and restore compatible settings if needed. For ZIP installs, return to the previous folder. For a rollback to 0.3.1, keep its original settings folder. Later changes are independent.

## Repair

End control and exit from the tray. Reopen the same MSI and select **Repair**. Verify that Start opens the expected copy and that **Settings → Control access** reports Ready for the owner on a supported laptop. If verification fails, keep control off and review the service setup before retrying.

## Uninstalling

Undo any optional [button remap](predatorsense-button.md) first, disable **Start at sign-in** and exit using the tray. Remove RimePilot in Windows Settings → Apps or remove the extracted portable folder. User settings, hardware profiles and update downloads remain. Keep a backup before removing any user files.
