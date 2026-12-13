# Hardware session and privileges

## Normal launch

The MSVC build embeds an asInvoker manifest. The dashboard, classic controls and tray refuse elevated launches. The optional installers require administrator rights to copy into Program Files and register tasks. Both scheduled tasks use Limited. Reinstall previously configured tasks before using this build. No privileged service is installed.

The interface checks the manufacturer and product from Windows. Only the reviewed Acer PT515-51 offers **Enable hardware control**. A family match alone cannot expose the action. The independent inspection window has no broker command handler. Local reports omit preferences, game names, serial number fields and diagnostic errors. Review free-form firmware strings before sharing.

## Control session

1. The UI creates one local, first-instance named pipe. It requests elevation for a second instance of the same executable using [runas](https://learn.microsoft.com/en-us/windows/desktop/shell/launch). Only a numeric process ID is passed. Cancellation leaves the interface locked.
2. The UI checks the connecting process against the PID from the launch handle. The helper checks its elevated token, machine profile, server PID, executable path and account SID. It refuses a different administrator account. The client uses [identification-only security quality of service](https://learn.microsoft.com/en-us/windows/win32/ipc/impersonating-a-named-pipe-client). Remote clients are disabled. The pipe uses the creator's default Windows security descriptor. A machine-wide mutex prevents overlapping hardware sessions.
3. After a versioned handshake, the helper confirms the exact three fan slots and both temperature sensors via read calls. A mismatch closes the session before restore. BIOS version is informational. New model profiles require their own layout and calibration.
4. The helper accepts bounded JSON frames (16 KiB) and a fixed set of controller requests. It never accepts a raw WMI payload, path, command line or reboot request. The user interface handles restart confirmation. The helper reads power directly from Windows, owns the curve timer and sends snapshots to both interfaces. The event subscription and pipe I/O run outside the controller loop.
5. Tray **Exit**, pipe loss or 15 missed one-second checks end the session. Cleanup attempts to turn off Turbo events and hand active curves back to firmware, including release of Eco limits. Manual settings may persist. A forced kill of the helper, stalled firmware or power loss can prevent cleanup. Verify device state before resuming control.

## Verification required before release

The build is unsigned. Use a trusted installation directory and review the UAC path. Matching account and path does not establish binary integrity. Review the IPC and installer code before broad distribution. Test first with no saved hardware settings and competing utilities closed.

- Verify the UI runs at normal integrity under a split-token Windows account. Cancel UAC, check that no mode is restored, then retry. Check the separate elevated PID and its lifetime.
- Check missing sensors, hardware errors, unplugging, sleep, resume, tray exit and UI process loss on a physical PT515-51. Check fan duty, power plan and GPU limits independently.
- Verify the inspection UI never displays the control action, including on the supported model. Use a sanitized report for each new model.
- Local checks include the two-process Windows pipe test, mock controller tests, the optional embedded WebView2 test, browser tests and the post-build permissions script. These do not approve a UAC prompt or perform a live firmware write.
