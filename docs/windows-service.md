# Windows service and startup

In [0.3.5](releases/v0.3.5.md), **Auto on AC** starts control with the Default profile when sign-in conditions allow. **AutoPilot** is a separate, session-only choice. It can continue in the tray after you explicitly turn it on. Changing the sign-in option does not arm AutoPilot.

Only the verified Acer PT515-51 can start fan and performance control. The [full installer](installation.md#upgrading-to-035) adds RimePilot Control on demand. The dashboard and tray stay at normal user rights. The ZIP uses a separate UAC approval for each full control session. The installed edition requires the service. Sensor-only access, battery policy and frame tracing keep their separate approval flows.

## First run

Open the app normally. Check the detected model and select **Monitor only**, **Default** or **Saved profile**. Default is preselected when the control path is available and the initial conflict scan is clear. Start full control explicitly to apply it. Default uses the same power and recovery checks as automatic startup. Use manual control for recovery. **Skip setup** leaves the current session in monitoring and preserves existing startup preferences.

The portable ZIP keeps `RimePilot.portable` next to the executable. Extract it into a trusted folder. The marker selects the distribution, grants no privilege and cannot connect the portable binary to the installed service. The helper requires interactive Windows approval from the same user. The tray and dashboard run normally. Automatic sign-in control requires Full installation. Both editions share the same per-user preferences.

## Control access

Open **Settings → Control access**. Refresh checks local status without starting the service. In Overview, **Enable full control** checks the service and scans for competing tools. Close other fan utilities before choosing **Start control**. Manual activation can restore the model's saved settings. If a previous session left cleanup work, the first manual connection is for recovery only.

| Status | Next step |
| --- | --- |
| Not installed | Run the MSI with **Windows service** selected, then open the installed copy. |
| Other copy | Exit the other installation and run the protected copy normally. |
| Unavailable | Check the account, active console, model and installation. Inspection locks control. |
| Ready | The service is stopped. Start control when needed. |
| Busy | Wait for the previous session to finish, then refresh. |
| Connected | Control continues in the tray. **End control** or Tray → **Exit** requests cleanup. |

## At Windows sign-in

Choose an option and click **Save for sign-in**. This changes the current user's next sign-in, leaving the running session alone. Automatic options require a ready or connected service. Disable startup before moving or uninstalling the app.

| Option | Behavior |
| --- | --- |
| Off (default) | Open RimePilot manually. |
| Tray only | Start the tray without a dashboard or active controller. |
| Auto on AC | Request control once if plugged in at sign-in. On battery, keep only the tray. |
| Auto always | Request control once on AC or battery. |
| Last on AC | When plugged in, try the last saved standard Eco or Balanced preset. Otherwise use Default. On battery, keep only the tray. |

**Last on AC** reads the permanent model profile. Temporary game overrides do not count. A missing preset, Turbo, a manual profile, conflicting mode flags, a custom curve for the selected mode or a nonstandard Eco clock cap leads to Default. A storage error stops activation. The saved effect and zone colors survive later tray profile edits without applying them to the keyboard.

The service supports [graphics load hints](gaming.md#activity-and-graphics) from the resident host for an active Adaptive session. Only aggregate percentages and a video flag reach the service. Hints expire after five seconds and are cleared when the session ends, the requested rule changes or Windows resumes. The service still applies its own power and temperature checks. Install matching app and service builds for this feature.

For [AutoPilot priority](gaming.md#autopilot-priority), Standard keeps the earlier command format. Only controllers advertising `priority` accept the new adaptive request with a guard value and a priority ID. The controller maps the ID to fixed timing windows. Nonstandard timing never applies to game rules. Older services require Standard when Adaptive power is enabled.

The optional [keyboard timer](gaming.md#display-and-lighting) uses a separate boolean request from the host. The helper independently checks its keyboard capability, the active adaptive session and known battery power before temporarily requesting 30 seconds. Expiry after 12 seconds without renewal initiates restoration on the next power check. The saved keyboard preference does not change. Brightness and display mode changes stay in the interactive standard-user process.

The resident host matches the exact executable, fixed arguments and [current user's Run entry](../crates/app/src/login.rs). A command-line flag alone cannot opt in. Startup requires an available tray and an eligible device. Windows Startup Apps policy may block launch. There is no background retry or service discovery timer. Power changes after sign-in do not start a second session.

Automatic activation checks the sensor layout, known power source, competing tools and pending recovery. A failed check leaves control off. Resolve the cause and use manual activation to recover. The service starts with normal GPU clocks and Turbo off. The two Auto startup options select Default and leave fan speed to firmware. AutoPilot is a separate switch for the current session. It skips keyboard effects and custom curves at startup. Saved settings are not overwritten on sign-in. Later edits save the current session's settings. Keep other hardware managers disabled, as detection cannot cover every tool or later launch.

## Local validation

Build in a separate folder and extract both packages without installing anything.

```powershell
./scripts/build.ps1 -BuildFolder phase96b -Test -Desktop -Lint
./packaging/build.ps1 -BuildFolder phase96b -Candidate
./packaging/test.ps1 -BuildFolder phase96b -Candidate
./packaging/ControlService.ps1 -Action Plan -BuildFolder phase96b
```

[Plan](../packaging/ControlService.ps1) reads the MSI source and candidate hashes. After a separate approved physical installation, run `./packaging/ControlService.ps1 -Action Verify` under the installing account to check the registered path, account, startup type, privilege list and matching versions. It does not start or install anything. Verify shortcuts, Ready status and stopped idle service before any hardware test.

WiX 3 emits CNDL1150 for native service configuration. The package uses [MsiServiceConfig](https://learn.microsoft.com/en-us/windows/win32/msi/msiserviceconfig-table) to specify required privileges. It does not configure [failure actions](https://learn.microsoft.com/en-us/windows/win32/msi/msiconfigureservices-action). The installer uses [FormattedSDDLText](https://learn.microsoft.com/en-us/windows/win32/msi/formattedsddltext) for account lookup. Validate both the resulting ACL and privilege list on Windows. The client and service reject an unexpected privilege list.

## Access and lifetime

- The [service entry point](../crates/service/src/main.rs) accepts one decimal tray PID from the Service Control Manager (SCM). It has a fixed owner SID in its administrator-managed configuration. The user has [query and start rights](https://learn.microsoft.com/en-us/windows/win32/services/service-security-and-access-rights). Configuration, deletion and stop rights are reserved for administrators and SYSTEM.
- The process uses LocalSystem to reach the existing WMI adapter and machine recovery journal. Setup requests only change-notify and impersonation as [required privileges](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_required_privileges_infow). This is still a highly privileged process. Review the account choice and permissions before public distribution.
- The [transport](../crates/broker/src/service.rs) checks the protected executable paths, service configuration, non-elevated user, owner SID, active physical console and pipe peer PIDs. The host checks the service process against [SCM status](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-queryservicestatusex). The service also checks its own registered image, owner argument, account, service type, demand startup and [running PID](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-queryservicestatusex) before accepting a session. The service keeps the host process handle, uses an identification-only local connection and rejects remote sessions. This trust model includes the authorized desktop account.
- The controller resolves [roaming application data](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath) for the verified desktop token. File operations on profiles and Eco recovery markers use that user’s rights. The broker never takes a file path or executable argument from the dashboard.
- The same hardware lock, model and layout checks, two-step handshake, power gates, heartbeat and [recovery journal](safe-recovery.md) apply. A stop request, console switch or lost host ends the session through the cleanup path. In-flight driver calls can delay shutdown. An incomplete cleanup can require another approved recovery session.

## Validation before release

The [automated smoke check](../scripts/test-service.ps1) verifies the plan and direct-launch rejection without installing anything. Rust tests cover PID matching, startup policy and simulated stop during a queued edit. The desktop test covers the bilingual sheet and sign-in selector.

In the phase 9.5 candidate on the PT515-51 the Full MSI installed, repaired, uninstalled and reinstalled successfully. Both shortcuts resolved to Program Files. Registered binaries matched the candidate digests, and existing profile hashes were unchanged through removal and reinstall. The standard account could open the service for query and start, while requests for stop, change configuration, delete, change ownership and edit permissions were denied. Reading the complete ACL was also denied. First-run Auto started without a second prompt. The dashboard displayed CPU and GPU temperatures and all three fan speeds. [Tray results](performance-validation.md#phase-95--installed-service-on-triton-500) cover one approved session. Tray exit stopped the service with exit code zero.

The 0.3.4 ZIP was also extracted to a separate directory and opened normally after closing the installed tray. With same-account Windows approval, **Auto** reached **Control active** and displayed both temperatures and all three fan speeds while the installed service stayed stopped. Tray exit closed the portable helper. The installed copy then reopened in monitoring. No other hardware profiles were exercised in this check.

On the revised phase 9.6 MSI the user verified real temperatures, fan speeds and all three [native menu](native.md#tray-menu) shortcuts on the PT515-51 after manually starting Auto and parking the dashboard. No profile switch was attempted. The full installation retained the existing Auto on AC registration and the profile files.

After a Windows restart on AC, Explorer started the installed tray host with the exact registered arguments. The installed app and service matched the candidate hashes. The on-demand service ran without a dashboard. The user confirmed **Control active · Auto** without a UAC prompt. See the [post-restart measurements](performance-validation.md#auto-on-ac-after-a-windows-restart).

For repeat and additional field checks, record the original startup preference and obtain the user's permission before changing it.

1. With **Auto on AC** and the charger connected, confirm the tray appears without a dashboard or a second prompt. Verify Auto and service state.
2. With **Last on AC**, verify a previously saved stock preset. Check that the signed-in user and the protected executable match. Test a custom curve separately and confirm Auto without rewriting the profile.
3. On battery, both AC-only policies should leave the service stopped. Attaching AC later must not start control.
4. Confirm which startup preference and control state the user wants to keep. Record the installed hashes and actual results separately from simulated tests.

Use [check-sign-in.ps1](../scripts/check-sign-in.ps1) with `-BuildFolder phase96b -Expected AutoAC` before signing out. After signing in, leave the dashboard closed, keep the same power source and add `-AfterLogin`. The read-only check compares the installed binaries to the local build, the exact Run registration, process arguments and service status. It cannot confirm who started a process, the profile actually applied or whether a prompt appeared. Check the tray and user observation separately.

Further field checks include Last on AC, battery startup, alternate accounts, Eco restoration, shutdown cleanup, resume, lost connections and recovery. Confirm only one writable process exists. Compare **Control active** open and parked against the same profile using the [session sampler](performance-validation.md#measuring-an-existing-session) with `-IncludeService`. Record results separately from UAC-helper measurements.
