# Safe Recovery

Normal launches start in monitoring. On the verified Acer PT515-51, manual **Enable full control** can recover an interrupted session. [Opt-in automatic control](windows-service.md#at-windows-sign-in) skips activation while recovery is pending. Monitoring, **Read sensors**, inspection and benchmark launches never run recovery or restore settings.

The [Windows service](windows-service.md) uses the same controller and journal. Stopping the service, losing the tray host or switching away from the approved console closes the session. A forced termination may interrupt cleanup. Check fan and power state before retrying.

## Ending a session

In Slint choose **End control** in Overview or the device panel and confirm. This keeps the dashboard open. Tray **Exit** also ends control. Hiding or minimizing the window keeps the helper and any active curve running.

Intentional parking can close the dashboard process while the host maintains control. A crash or broken dashboard pipe outside that handoff ends control. If the helper disconnects while parked, check the tray status and reopen the dashboard for the reason. A lost connection alone cannot confirm fan or power settings.

| Last confirmed selection | What the helper tries to do when control ends |
| --- | --- |
| Manual Auto, Max or Custom | Leave the selected fan modes in place. To hand both groups back explicitly, choose **Default** before ending control. |
| Balanced | Hand both groups to firmware Auto. |
| Eco | Hand both groups to Auto, release RimePilot's clock limit and switch back from its Eco power plan. A different plan selected outside the app stays active. |
| Turbo applied by RimePilot | Clear the Turbo flag and LED, request Normal GPU speed and return the fans to Auto. |
| Turbo already present when first inspected without saved settings | Observing that state alone does not give the app ownership of it. |

The broker asks every detected fan slot for its mode before reporting a successful Auto handoff. This verifies the reported mode. It cannot verify the mechanical operation of the fans. Recovery leaves saved curves, manual percentages, lighting, display and USB preferences intact. A later approved session can apply saved profiles again.

Profile transitions check the expected mode of the CPU fan and both GPU fans individually, including mixed manual choices. Curve fallback to Auto and restart in Custom also require confirmation. Steady curve ticks do not add mode queries. An owned Turbo transition checks the reported flag, GPU level and LED when available. A mismatch stops the session before saving the change. A missing slot suspends writes through the old layout. Mode confirmation does not validate the requested duty percentage, actual RPM or airflow.

## If something goes wrong

- **Sensor interruption** during Balanced or Eco switches both groups to Auto. Two consecutive valid CPU and GPU temperature samples are required to restart the curve. Readings come from the device adapter. The Windows GPU display fallback never drives cooling.
- **AutoPilot power transitions** between Eco and Balanced preserve cooling history and pending sensor recovery. Resume discards old samples, including in a temporary session started after sign-in. The independent cooling indicator clears during firmware fallback.
- **Repeated zero RPM** ends the active AutoPilot control session and requests normal recovery. For each supported fan commanded at 35% duty or more, the service allows four seconds for spin-up and checks RPM at most once per four seconds. Three consecutive valid zero readings on the same fan are required. Positive, missing or invalid readings interrupt the count. A lower command, sensor fallback, resume or a gap over eight seconds resets the check. The two GPU fans are checked separately. RPM is not a percentage of commanded duty. This check cannot diagnose a mechanical failure.
- **Connection lost** means the dashboard has no confirmation of the hardware state. Check temperatures, fan behavior and the Windows power plan. A surviving helper attempts cleanup on pipe loss, a failed response or 15 missed one-second checks.
- **Interrupted session cleaned up** means an approved connection ran pending cleanup only. Check the readings and choose **Enable full control** again when ready to apply preferences.
- **Recovery incomplete** means at least one operation or its record could not be confirmed. Check the device before another attempt. The helper retains outstanding work for the next approved connection. Avoid running multiple fan utilities together.
- **Fan layout changed** suspends firmware writes. Recheck the device and sensor layout before trying again. An inaccessible or invalid recovery record blocks control.

A helper that has been killed or is stuck in a driver cannot guarantee immediate cleanup. No background service silently elevates or restarts it. A sudden loss of power can also interrupt Windows persistence. Treat unconfirmed hardware state as unresolved.

## Implementation and tests

The [broker loop](../crates/hardware/src/broker/session.rs) owns the [recovery state](../crates/hardware/src/broker/recovery.rs). Before changing a profile or writing fan modes it records the pending work in a machine-wide DWORD at `HKLM\SOFTWARE\RimePilot\Recovery`, value `PT515-51.v1`. Its four bits cover fans, Eco, Turbo and button events. It contains no executable instructions, paths or user identifiers. A successful manual change removes the temporary fan obligation. Steady curve ticks do not update this record. Each cleanup pass attempts independent steps and removes successful obligations. There are at most two passes per session.

The helper saves the previous Windows power plan with restricted file access before applying Eco. A separate volatile marker tracks RimePilot's NVIDIA clock limit for the Windows session. Older power plan records can trigger a cleanup-only connection. The helper does not assume ownership of an unmarked GPU clock cap. Each NVIDIA utility invocation has a three-second process wait limit.

At resume the broker probes capabilities again before replaying saved settings. A changed fan mask prevents writes through the old layout. After a successful check the broker refreshes power eligibility and starts active curves from fresh temperatures. Unknown AC status disables overclocking. The dashboard clears stale history and Turbo availability independently.

Run the following checks on Windows from the repository root.

```powershell
cargo test --locked --lib broker::session -- --test-threads=1
cargo test --locked --lib system::tests::recovery_marker_round_trip_in_an_isolated_user_key
.\scripts\build.ps1 -Test -Desktop -Lint
```

[Fault injection](../crates/hardware/src/broker/recovery_tests.rs) uses the simulated PT515-51, in-memory recovery state and a substitute settings writer. The registry round-trip uses an isolated current-user test key. The Slint desktop test uses a mock callback to check the release button in English and Persian. None of these checks approves elevation or tests real fan writes.

## Physical validation still required

Start with the [sensor check](device-support.md#read-only-field-check). Use a dedicated PT515-51 with a known baseline and no competing controller. Record BIOS, app build, starting fan modes, power source, active power plan and GPU settings. Keep the system idle for the first checks. Stop if readings are unavailable or behavior is unexpected. Never force a fault during a game or stress test.

| Scenario | Evidence to record |
| --- | --- |
| Monitoring and UAC cancellation | No restore, power plan change or active control indicator. |
| End control and tray exit | Independently confirm both groups and the third fan report Auto after a curve, verify Eco plan and cap removal, check Turbo flag and LED. Repeat with manual fan choices and verify they remain unchanged. |
| Dashboard loss with helper still available | Confirm the helper exits, then check fan modes, power plan and clock settings independently. |
| Interrupted helper | Use an isolated test fixture first. Verify monitoring stays read-only and the next approved session performs only pending cleanup. |
| Sleep and resume | Check fresh temperatures and power eligibility before a curve restarts. Confirm stale chart samples are gone. Repeat with the dashboard hidden. |
| Battery and reconnect | Confirm Turbo stops at the power boundary and stays off after reconnecting AC. Check the saved choice separately. |

For resource measurements see [performance validation](performance-validation.md). Record failures as well as successes before promoting a new device profile.
