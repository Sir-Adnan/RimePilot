# PredatorSense button

## Recommended setup on Predator Triton 500 PT515-51

1. Open the native app normally. In **Settings**, enable **PredatorSense key**.
2. Turn on **Close to tray** and **Start at sign-in** to keep the lightweight tray host available after closing the dashboard and after restarting Windows.
3. Press the dedicated PredatorSense button to show the dashboard. Press again with RimePilot in front to hide it. **Exit** from the tray stops the listener.

The opt-in listener uses Windows Raw Input. It keeps only the matched key state and press time. It does not record text, block input or modify Windows keyboard mappings. Repeated key-down messages and a possible launcher echo are suppressed. Inspection and benchmark sessions never listen. The button can also be enabled for one initial host launch with `--predator-key`. Use `--toggle` from an external launcher for any model.

Avoid enabling two vendor launchers for the same key. The setting is specific to Acer PT515-51. Even other Triton variants can report different events. A real press and logon test on this model are still needed.

## Starting after full exit

The optional **PredatorKey.ps1** next to the native executable maps the measured `E0 75` key to Windows **Launch App 1** (`E0 6B`). This keyboard remap affects **all Windows users** and requires a restart. The shortcut in `%LOCALAPPDATA%\RimePilot\PT515-51.lnk` targets the current copy of `RimePilot.exe --toggle` for your account only. Other Launch App 1 buttons may also launch RimePilot. Explorer may ignore the press while an elevated window is focused.

Use this only if you need launch after **Exit**. Turn off the in-app listener when using the remap. Do not combine with the old scheduled task scripts. The new script refuses an existing AppKey 17 binding or a conflicting source scan code.

Review the script in the installation folder. In PowerShell, check status first. For portable use, change the folder to your extracted ZIP.

```powershell
Set-Location "$env:LOCALAPPDATA\Programs\RimePilot"
.\PredatorKey.ps1 -Action Status
.\PredatorKey.ps1 -Action Enable -WhatIf
```

To opt in, use an administrator PowerShell **under the same account**, in that folder. Restart Windows after enabling.

```powershell
.\PredatorKey.ps1 -Action Enable
```

Before moving or uninstalling RimePilot, undo the optional remap from the same folder and restart again.

```powershell
.\PredatorKey.ps1 -Action Disable
```

If a binding has been changed by another utility, automatic removal stops. Review the changed configuration before proceeding. The MSI never runs this script. Only the PT515-51 profile is eligible. Real machine remapping and restart tests are pending.
