# Hardware session and privileges

## Normal launch

The MSVC build embeds an asInvoker manifest. The dashboard and tray refuse elevated launches. The [0.3.4 installer](installation.md#upgrading-to-034) adds the [Windows service](windows-service.md) by default. It runs only for a control session under the configured account policy. The portable edition uses a per-session elevated controller.

The interface checks the manufacturer and product from Windows. Only the reviewed Acer PT515-51 offers **Enable hardware control**. A family match alone cannot expose the action. The independent inspection window has no broker command handler. Local reports omit preferences, game names, serial number fields and diagnostic errors. Review free-form firmware strings before sharing.

## Slint desktop

The [development build](developer-guide.md#control-ownership-in-the-development-build) uses a standard-user Win32 tray host and a separate Slint window process. Their inherited byte streams carry display, session and lifecycle messages. The managed window can open a control session. The [native tray menu](native.md#tray-menu) can change a preset within an existing parked session. Automatic sign-in is a separate host-only event. Direct elevated UI launch shows a bilingual guide and exits. Scanning for other tools, elevation and hardware calls run off the UI thread. During approval the hidden renderer stays loaded. A confirmed session can continue in the tray after an intentional dashboard exit. Game tracking still keeps the renderer loaded. Restarting Windows after a GPU mode change remains a user action.

On an automatic Windows resume notification, the native tray forwards a wake event to the current renderer. The dashboard clears chart pins, CPU timing, sensor values and the displayed Turbo eligibility. It ignores pending pre-resume sensor results and refreshes the visible display. A paused renderer stays paused. The existing active control session still handles its own power transition. A parked dashboard stays unloaded. Only the benchmark host reports a resume acknowledgement to the test harness.

### Release checks and shortcuts

Only an explicit Settings action starts a GitHub release request on a worker thread. A second action streams the versioned MSI, checks its size and SHA-256, then exposes the download folder. Installation is manual. The tray handles the optional PT515-51 shortcut without a hook or a broker. The separate cold-launch remap needs an administrator terminal and restart. Setup does not invoke it.

### Battery policy

[Battery Care](battery-care.md) reads aggregate Windows capacities as a standard user. The tray registers for power changes only when reminders are enabled. Five exact Acer products can request a separate PID-pinned, single-operation pipe. The child accepts `--battery-check` with the parent PID. Only three of those products may request `--battery-80` or `--battery-default`. Both sides enforce the distinction. The pipe must echo the same operation. Every request needs its own Windows approval. Neither gaming role accepts battery policy commands. No arbitrary percentage, calibration, path or registry input crosses this channel.

### Optional game metrics

The Quick panel uses the existing native window and control session. Only the local tray receives launch requests for the full dashboard, Quick panel or toggle. These requests carry no hardware commands. Inspection and benchmark windows use isolated hosts. Tray-only startup uses `--hidden`. Only [explicitly configured automatic startup](windows-service.md#at-windows-sign-in) can request a service session without the renderer.

The native [gaming overlay](gaming.md#gaming-overlay) runs on the dashboard thread and has no access to the controller. A background worker first tries a PID-filtered ETW session at normal rights. With explicit user approval after an error, the dashboard may launch `--frames <dashboard-pid>` on a separate local pipe. The helper uses the same identity and process checks as the sensor pipe. It accepts one game PID and subsequent foreground timestamp boundaries. It returns bounded arrays of interval lengths in microseconds. The role has no hardware command loop. The UI never requests this role in inspection or benchmark mode.

The frame helper stops on disconnect, game exit or request timeout. Normal shutdown stops the owned trace. A forced kill of the process that owns the trace can leave Windows tracing active until the session is stopped or Windows restarts. RimePilot never terminates another trace session. Tracking is opt-in per renderer. There is no frame log on disk.

### Optional sensor-only access

When standard-user reads fail on the verified model, the native dashboard offers **Read sensors**. The separate `--sensors <pid>` role requires explicit confirmation and Windows approval. It shares the process checks and hardware mutex with the controller. After an independent handshake and layout check, the read-only loop accepts only sample and heartbeat requests with a null argument. It skips saved settings, restore, events and power limits. End this session before requesting control. Parking the renderer in sensor-only mode closes the connection. Opting into game tracking keeps the renderer resident. Inspection and benchmark launches cannot request either helper.

The Slint display can query Windows graphics adapter temperature on a bounded worker when the vendor GPU reading is missing. This reading is used only for display and history. It cannot authorize control or drive fan curves.

The [field check](device-support.md#read-only-field-check) runs at normal integrity. Its only optional helper is the sensor role, requested explicitly with `--validate-hardware --read-sensors` on a PT515-51. It uses the same approval, pipe and layout checks. There is no automatic escalation on a standard read failure. The sensor report intentionally includes temperatures and fan RPM and is separate from the compatibility summary.

## Monitoring session

Windows resource counters run in the ordinary dashboard process. A separate standard-user thread performs Acer Get requests on eligible models. It uses an empty settings value, skips restore, leaves power plans alone and receives only a request to sample. Inspection never creates a hardware client. Hiding or minimizing stops display polling. An outstanding firmware read can finish in the background. Its result is discarded on reset or transition to the helper.


## Portable control

The ZIP marker selects the portable path. A full control request starts the same executable with `--portable-control` and the tray PID through Windows approval. The portably launched helper verifies an unelevated host with the same account, image and active console session. Its local pipe name is separate from sensor and service roles. The same model gate, hardware lock, restricted file access, handshake and recovery apply. The marker and a matching path cannot establish trust in a downloaded file. Check the package before extraction.

## Control session

1. The host checks the service account, required privileges, demand-start mode, protected paths and approved owner. It creates a local first-instance pipe and starts the service with its numeric tray PID.
2. The host verifies the pipe client PID against the running service. The service checks its identity and privilege configuration, the non-elevated desktop token, model, protected image, active console, owner SID and pipe server PID. The client uses [identification-only security quality of service](https://learn.microsoft.com/en-us/windows/win32/ipc/impersonating-a-named-pipe-client). Remote clients are disabled. The pipe uses the creator's default Windows security descriptor. A machine-wide mutex prevents overlapping hardware sessions.
3. After a versioned handshake, the helper confirms the exact three fan slots and both temperature sensors via read calls. The writable client sends `prepare`, waits for a verified reply and sends `start` for manual activation or `sign-in` with a Boolean AC-only policy for an opted-in host launch or explicit first-run Auto selection. A separate exact `["sign-in","last-ac"]` request represents the AC-only saved preset policy. A mismatch or disconnect during verification ends the session before restore. Connecting has a 12-second deadline and each complete reply has a 20-second deadline. A client timeout closes the pipe. It cannot interrupt a driver call already in progress or establish that a previous change was undone. BIOS version is informational. New model profiles require their own layout and calibration.
4. The helper accepts bounded JSON frames (16 KiB) and a fixed set of controller requests. It never accepts a raw WMI payload, path, command line or reboot request. The user interface handles restart confirmation. The helper reads power directly from Windows, owns the curve timer and sends snapshots to the active dashboard. The event subscription and pipe I/O run outside the controller loop.
5. Slint **End control**, tray **Exit**, pipe loss or 15 missed one-second checks end the session. The helper uses [Safe Recovery](safe-recovery.md) to release its own active profile and check all three fan modes. Manual fan choices persist. A completed release sends a terminal result to the client. A lost pipe leaves the client without confirmation.
6. Only a new approved writable session on the verified layout can replay incomplete cleanup. That connection ends before settings restore or event registration. A failed cleanup stays pending. Neither read-only role loads the recovery record.

## Native automation

The service checks for known competing utilities once during automatic startup. Only the standard-user client tracks games, reads [game rules](gaming.md) and registers optional global shortcuts. The verified writable helper accepts `game` with `"balanced"`, `"eco"`, `"standby"` for battery-only behavior, `["balanced",85]`, `["balanced",90]` or `null` to release. Requests convey neither executable names nor sensor values. The controller checks its own power gate and raw temperature pair, keeps the prior selection in memory and excludes the temporary selection from settings saves. The response separates the requested rule, threshold, effective mode and reason. A manual selection clears ownership. `smart` accepts a Boolean on a compatible layout. These two commands are unavailable to the read-only helper. The regular recovery journal also covers temporary profiles.

## Verification required before release

The build is unsigned. Use a trusted installation directory and review the installation and service permissions. Matching account and path does not establish binary integrity. Review the IPC and installer code before broad distribution. Test first with no saved hardware settings and competing utilities closed.

- Verify the UI runs at normal integrity under a split-token Windows account. Cancel the confirmation, check that no mode is restored, then retry. Check the separate service PID and its lifetime.
- Check missing sensors, hardware errors, unplugging, sleep, resume, tray exit and UI process loss on a physical PT515-51. Check fan duty, power plan and GPU limits independently.
- Verify the inspection UI never displays the control action, including on the supported model. Use a sanitized report for each new model.
- Local checks include the two-process Windows pipe test, mock controller tests, Slint desktop tests and post-build manifest checks. These do not approve a UAC prompt or perform a live firmware write.
