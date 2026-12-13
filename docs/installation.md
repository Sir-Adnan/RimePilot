# Installation

- [Requirements](#requirements)
- [Install](#install)
- [Coming from PredatorSense](#coming-from-predatorsense)
- [First start](#first-start)
- [Start at logon](#start-at-logon)
- [Running the setup scripts](#running-the-setup-scripts)
- [Updating](#updating)
- [Uninstalling](#uninstalling)

## Requirements

- **Windows 10 or 11, 64-bit.**
- **Microsoft Edge WebView2 Runtime** for the main dashboard and compatibility screen.
- **Acer Predator PT515-51** for control. Other machines open read-only identification. See [Device support](device-support.md).
- **Windows 10 version 1809 or later** for the optional PredatorSense button setup (it starts the
  app through `conhost --headless`).
- **Hardware control** requires UAC approval with the same account. Run the dashboard normally. Device identification and appearance settings require no elevation.
- **Optional:** the NVIDIA driver, which installs `nvidia-smi`. Without it, Eco mode still works
  but can't cap the GPU clock.

Nothing else is needed: no .NET, no Visual C++ redistributable, no driver.

## Install

1. Use a trusted local RimePilot.zip build, or follow the build instructions in the README.
2. Unzip it into a folder of your choice, for example `C:\Tools\RimePilot`. The optional
   start-at-logon and button setups copy `RimePilot.exe` to `C:\Program Files\RimePilot`
   and run that copy, so moving the folder afterwards doesn't break them.

The folder holds:

| File | What it is |
|---|---|
| `RimePilot.exe` | The program |
| `README.md`, `LICENSE` | Overview and license. See the docs folder. |
| `tools\install-autostart.ps1`, `tools\uninstall-autostart.ps1` | [Start at logon](#start-at-logon) |
| `tools\install-predatorsense-button.ps1`, `tools\uninstall-predatorsense-button.ps1` | [PredatorSense button setup](predatorsense-button.md) |
| `tools\common.ps1` | Shared by the scripts above |

If you'd rather build it yourself, see [Building from source](../README.md#building-from-source).
The setup scripts then find the program in `target\release` automatically.

## Coming from PredatorSense

PredatorSense and RimePilot both control the same fans, LEDs and settings, and running both
makes them fight. Its background service can, for example, put its own fan mode back after you
change it. Either:

- **Uninstall PredatorSense** (Settings > Apps > Installed apps > PredatorSense). This is the
  cleanest option. Remove any separately listed PredatorSense service package too.
- **Or keep it but don't run it.** Exit PredatorSense, then in `services.msc` find its service
  (its program is `PSSvc.exe`; the display name varies by version) and set it to *Disabled*.

Your firmware settings (keyboard colors, GPU mode, …) stay where PredatorSense left them.
RimePilot reads them when control is enabled. The keyboard effect can't be read, so the lighting
is left untouched until you change it: see [First start](#first-start).

## First start

Exit any earlier Rusty Predator tray process first. Run `RimePilot.exe --inspect` to check compatibility or `RimePilot.exe` for a locked dashboard. Select **Enable hardware control** to start the helper on an eligible model. This development build is unsigned. Only run a build whose source and origin you trust.

- The window opens and a RimePilot icon appears in the notification area (tray). Windows may put
  it in the hidden-icons overflow (the `^` arrow). Drag it next to the clock to keep it visible.
- **Settings restore.** Without a settings file the controller reads the current configuration. Button monitoring and Eco recovery can still change system state. Use `--inspect` for a hardware-read-only session.
  From your first change on, your choices are saved to `%APPDATA%\RustyPredator\settings.ini` and
  applied again when control is enabled and after sleep.
- **Keyboard effect:** the firmware reports the zone colors but not the current effect, so the
  window shows **Static** even if PredatorSense left an animated effect (Wave, Breathing, …).
  RimePilot leaves the keyboard lighting exactly as it is until you change the lighting
  yourself in the window. From then on, your lighting is restored when control is enabled.
- Closing the window (×) hides it to the tray, so the hardware buttons and fan curves keep
  working. To quit, right-click the tray icon and choose **Exit**. Exiting from Balanced or Eco
  puts the fans back on the firmware's Auto and removes Eco's limits; your mode comes back at
  the next hardware session. Other fan settings stay as they are, since the firmware keeps them.

Next: the [user guide](user-guide.md) walks through every control.

## Start at logon

Enable control after signing in for these features:
- the Turbo button's fans and LED,
- the Balanced and Eco fan curves,
- restoring your settings after sleep.

To start it in the tray at every logon (without a UAC prompt), run this in an **administrator**
PowerShell in the RimePilot folder (see [Running the setup scripts](#running-the-setup-scripts)):

```powershell
powershell -ExecutionPolicy Bypass -File .\tools\install-autostart.ps1
```

This copies `RimePilot.exe` to `C:\Program Files\RimePilot` and registers a scheduled
task named **RimePilot** that runs that copy with `--hidden` at logon with limited rights. The task starts the interface only. It never auto-approves hardware control. Reinstall both optional tasks when migrating from FrostCore or Rusty Predator.

To undo it:

```powershell
powershell -ExecutionPolicy Bypass -File .\tools\uninstall-autostart.ps1
```

## Running the setup scripts

The scripts in `tools\` change system settings (scheduled tasks, a keyboard remap), so they must
run in an **administrator** PowerShell:

1. Open Start, type `PowerShell`, right-click **Windows PowerShell** and choose **Run as
   administrator**.
2. Go to the RimePilot folder, e.g. `cd "C:\Tools\RimePilot"`.
3. Run the script with `powershell -ExecutionPolicy Bypass -File .\tools\<script>.ps1`.
   `-ExecutionPolicy Bypass` applies to that one run only. It doesn't change your system's
   script policy.

If `RimePilot.exe` is somewhere else, pass its path: `... -File .\tools\install-autostart.ps1
-Exe "D:\Apps\RimePilot.exe"`. The install scripts copy it to `C:\Program Files\RimePilot`.

## Updating

1. Right-click the tray icon and choose **Exit**.
2. Replace `RimePilot.exe` with the new one, in the same folder.
3. If you use [start at logon](#start-at-logon) or the
   [PredatorSense button setup](predatorsense-button.md), run one of their install scripts again.
   When migrating from Rusty Predator, reinstall both tasks if you used both. The installer copies the new version to `C:\Program Files\RimePilot`, which both setups use.
4. Start it again, or log off and on if you use start at logon.

Settings files from pre-release builds are read and converted automatically. That includes fan
percentages saved before the duty calibration and the old "silent" / "quiet" mode names.

### From Predator Lite (0.1.1 or older)

The app used to be called Predator Lite, and the program file now has a new name:

1. Right-click the tray icon and choose **Exit**, then delete `predator-lite.exe`.
2. Put `RimePilot.exe` and the `tools` folder in its place.
3. If you use [start at logon](#start-at-logon) or the
   [PredatorSense button setup](predatorsense-button.md), run its install script again. It
   replaces the old scheduled task and shortcut.

Your settings carry over: the first start moves `%APPDATA%\PredatorLite` to
`%APPDATA%\RustyPredator`, and Eco renames its power plan the next time it runs.

## Uninstalling

1. Undo the optional setups, if you used them:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\tools\uninstall-autostart.ps1
   powershell -ExecutionPolicy Bypass -File .\tools\uninstall-predatorsense-button.ps1
   ```
   The button removal needs a restart to give the button back its original scan code. Once both
   are undone, the copy in `C:\Program Files\RimePilot` is deleted too.
2. Set both fan groups to **Auto** if they aren't, then right-click the tray icon and choose
   **Exit**. The firmware keeps the last fan mode after the app is gone.
3. The old and new programs share `%APPDATA%\RustyPredator`. Keep it if you use the older version. Back up settings before removing this folder or the local WebView2 cache in `%LOCALAPPDATA%\RimePilot`.
4. If you ever used Eco mode, remove its power plan.
   - **Control Panel:** Control Panel > Power Options, select another plan first, then delete
     **RimePilot Eco** (or **Predator Lite Eco**, if you last used Eco before the rename).
   - **Command line:** `powercfg /list` to find its GUID, then `powercfg /delete <GUID>`.

Firmware settings (keyboard colors, GPU mode, …) stay as you last set them. They live in the
laptop, not in Windows. The Win key is the exception: on the PT515-51 a full shutdown locks it
again, until something turns it back on.
