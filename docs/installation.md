# Installation

## Requirements

RimePilot 0.3.1 targets x64 Windows 10 and 11. The native Slint desktop uses the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe) and a working graphics driver. If OpenGL is unavailable, try `RimePilot.exe --skia` for Direct3D. WebView2 is used only by the classic source build.

[Check model support](device-support.md) before enabling hardware control. Only the exact Acer Predator PT515-51 profile can request it. Other models can use Windows monitoring.

## Install

1. Download the [Windows installer](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.1/RimePilot-0.3.1-x64.msi) or the [portable ZIP](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.1/RimePilot-0.3.1-x64.zip) and [SHA256SUMS.txt](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.1/SHA256SUMS.txt).
2. In your downloads folder run `Get-FileHash .\RimePilot-0.3.1-x64.msi` or change the extension to `.zip`. Compare the SHA-256 with the corresponding entry. This release is unsigned. Hashes check file integrity against the release. They cannot establish publisher identity. Windows may show an unknown publisher warning.
3. Run the MSI for your Windows account and open RimePilot from Start. It installs in `%LOCALAPPDATA%\Programs\RimePilot`. For portable use, extract the ZIP to a stable location and launch `RimePilot.exe` there. Both builds keep preferences in your user profile.

## Coming from PredatorSense

Close competing hardware utilities and disable their automatic launch before using control. The conflict scan may miss services or unfamiliar versions. Keep one controller active at a time. An optional [PredatorSense key](predatorsense-button.md) setting is available on PT515-51. No key remap, task or service is installed by the MSI.

## First start

Open normally. Select language, motion and tray behavior in Quick start. Use System to review compatibility. Monitoring works with standard rights. `--inspect` locks hardware controls. **Read sensors** and **Enable control** are separate, user-approved sessions on supported hardware. The latter can apply saved settings. See [Safe Recovery](safe-recovery.md) for shutdown and interrupted sessions. Physical validation is pending.

## Start at logon

Enable **Settings → Start at sign-in** to start just the tray. The quoted executable path and `--hidden` are written as `RimePilot.Slint` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. An entry pointing elsewhere is preserved. Windows Startup Apps policy can prevent launch. Disable before moving or removing the application.

## Running the setup scripts

The old scheduled task scripts in the source tree belong to the classic build. The native MSI and ZIP include a separate optional [PT515-51 launcher](predatorsense-button.md) for use after full exit. Review the system-wide change before opting in.

## Updating

**Settings → Check for updates** contacts the public GitHub releases API on demand. A newer stable version enables a second action to download its MSI to `%LOCALAPPDATA%\RimePilot\Updates`. The app checks size and SHA-256 against GitHub metadata before making the file available. Select **Open folder**, exit RimePilot from the tray, then run the installer yourself. Keep the dashboard open until the download finishes. Inspection and benchmark launches omit these controls. Portable users can download the next ZIP manually.

## Rollback

Keep the previous package and a backup of `%APPDATA%\RustyPredator`. The MSI schedules replacement inside the Windows Installer transaction. A late interruption can leave an extra version registered even if files were restored. If that happens, check Installed apps and remove the incomplete version before reinstalling your backup. After a successful upgrade, to revert manually, exit the app, uninstall the newer package, reinstall the previous verified MSI and restore compatible settings if needed. For ZIP installs, return to the previous folder. This is the first native release. A downgrade to the old WebView2 client is a separate installation.

## Uninstalling

Undo any optional [button remap](predatorsense-button.md) first, disable **Start at sign-in** and exit using the tray. Remove RimePilot in Windows Settings → Apps or remove the extracted portable folder. User settings, hardware profiles and update downloads remain. Older versions can share the same settings. Keep a backup before removing any user files.
