# Game profiles in the native Windows app

Open **Performance**. Game detection, global shortcuts and Smart Cooling start off. You can try detection without granting administrator access.

## Smart Profiles 2.0

**AutoPilot** runs for the current control session. Pick a base profile on **Overview**, then turn on **AutoPilot**. The highlighted profile shows what is running. **Default** hands fan speed to your laptop. Choosing a profile manually takes over immediately.

Use the sliders beside AutoPilot to open **Performance**. **Preview** checks decisions without applying them. Choose **End preview** or **Stop & edit** before editing. Without games, AutoPilot uses Eco on battery and adapts to demand on eligible AC. Adding a game lets you disable **Adaptive power** outside game sessions. Removing the last rule restores the adaptive policy for the next activation. A file import never turns on AutoPilot.

### AutoPilot priority

Choose a priority while AutoPilot is stopped. **Standard** keeps the original timing. Priorities adjust how long AutoPilot waits for sustained load outside game rules on eligible AC power. They never start Turbo, adjust fan thresholds or override thermal protection. Switching on battery, low charge, AC recovery and the 20-second return window stay the same.

| Priority | Heavy load before Balanced | Cool, light use before Eco |
| --- | ---: | ---: |
| Efficiency | 20 s | 45 s |
| Standard | 10 s | 90 s |
| Responsive | 6 s | 150 s |

### Live View

Open **Performance** while AutoPilot is running. **Power** shows the confirmed profile. The line below explains the decision. In **Preview** the title shows a recommendation and no settings are applied. Hover a status to see its explanation, or select it to pin the detail.

The cooling row shows the CPU and GPU temperatures and their reported fan speeds. The bars use a 0–100 °C visual scale. The numerical reading remains visible above that range. A dash means unavailable. Zero RPM is a reported value. Even in Preview these are sensor readings, never predicted speeds.

For example, on battery, Eco can limit power while a rising GPU temperature makes the GPU fan speed up. If the laptop takes over fan control, the cooling row identifies the fallback separately. Display and keyboard controls are opt-in.

Expand **Power decisions** for the latest eight changes, newest first. Times are minutes and seconds since the start of Preview or live automation. The history stays in memory and contains no process names. Live decisions survive hiding the dashboard. Ending automation discards its history. Preview starts a new simulation when its renderer reopens.

| Pearl · English | فارسی · Amber |
| --- | --- |
| ![AutoPilot decisions in Performance](images/autopilot-en.png) | ![تاریخچهٔ تصمیم‌های اتوپایلوت](images/autopilot-fa.png) |

These native Slint previews use simulated readings and an expanded history.

### Decision rules

The times below use Standard priority.

| Condition | Result during AutoPilot |
| --- | --- |
| Adaptive power on, no game | Begin with your chosen profile on eligible AC. Use Eco on battery, low charge or unknown power. An empty game list skips full process snapshots. Activity sampling still checks the foreground app locally. |
| Battery falling on AC | During adaptive use outside game rules, a drop of at least three percentage points from an observed high within ten minutes can trigger Eco. Charge must stay below 80% and at least three points below that high for 30 seconds. Resume normal decisions after recovering two points from the low or five minutes without a new low. |
| Sustained demand | Use Balanced after 10 seconds with 3D or compute load at least 60%, CPU at least 65%, or CPU at least 45% and RAM at least 85%. Both temperatures must stay below 80 °C. |
| Light use | Use Eco after 90 seconds with CPU at most 10%, RAM below 85%, GPU at most 15%, video decode below 3% and both temperatures at most 58 °C. Missing GPU data blocks a new light-use switch. |
| Return to base | After a workload, return after 20 seconds at CPU up to 35% and temperatures up to 68 °C unless GPU is active. After light use, return after 20 seconds below 80 °C with CPU at least 25%, an active GPU or missing GPU counters. GPU activity means 30% busy or video decoding at 3% or more. Sustained high and light conditions take precedence. |
| Eco game | Keep Eco on AC and battery. |
| Balanced game | Use Balanced while the power gate allows it. Switch to Eco if it closes, even with Adaptive power off. |
| Thermal guard at 85 or 90 °C | Three consecutive readings at or above the chosen threshold on either processor trigger Eco power limits. Independent fan control continues. Wait for ten consecutive readings with both sensors at or below 77 or 82 °C respectively before following power again. |
| Game closes | Resume Adaptive power if enabled, otherwise restore the pre-game selection. When still hot, AutoPilot can keep the active fan curve for up to 30 seconds before returning to the base profile. |
| Manual profile, fan, overclock or successful Turbo key change | Stop automatic changes. Turn AutoPilot back on to use the new selection as the base. An active overlay can keep read-only detection running. |

These initial timing and load thresholds are software defaults awaiting device validation. CPU and RAM come from Windows counters. The service samples on its existing two-second tick while adaptive decisions are eligible. It reuses CPU and GPU temperatures from the fan curve, reading them separately when firmware manages the fans. Invalid pairs, missing load samples and gaps over five seconds interrupt pending load decisions. Power loss and resume discard previous demand. An optional thermal guard covers adaptive power and Balanced game rules. It never selects Turbo.

These are switching preferences, separate from firmware protections. The temperature shown beside Thermal guard is the higher of two valid vendor readings. A Windows-only GPU temperature cannot trigger the rule. A gap over five seconds, resume or missing sensor breaks a streak. An active thermal limit stays latched through an outage while the fan controller falls back to firmware Auto. The **Smart Cooling** shortcut opens Cooling. This separate option speeds up the response to rising temperatures. AutoPilot leaves it as you set it.

Preview uses available readings at dashboard cadence. It can miss changes while minimized. AutoPilot requires explicit control and uses the helper’s existing two-second cooling loop and one-second power checks, including in the tray. Its counters start fresh. The header shows the suggestion or the confirmed decision. Turning off AutoPilot releases its temporary profile and stops detection.

### Activity and graphics

The **Activity** strip appears in **Performance** during preview and AutoPilot. Allow two readings to settle. Optional checks run every three seconds on AC and four seconds otherwise. During stable gaming, video, creative work or idle time, intervals extend to four seconds on AC and six seconds otherwise. On battery or unknown AC with charge at 20% or below, the interval is six seconds. The separate game watcher, fan checks and power checks keep their usual cadence.

The desktop worker compares the foreground app, fullscreen coverage, recent input, CPU load and graphics counters locally. It reads no window titles. Activity labels are estimates. A fullscreen application using at least 35% of a 3D engine can show **Likely gaming**. Games in a window and games with low GPU use may need an exact rule. An editor under high CPU load can show **Likely build** even while another app is busy. A known creative app such as Blender or Resolve can show **Creative workload** when its foreground process uses at least 35% of a 3D, graphics or compute engine. A different process using the GPU cannot establish that classification.

**GPU** shows the busiest measured engine across adapters. **VRAM** shows total dedicated memory in use across adapters in MiB. Missing counters show a dash. Video decoding, memory use and app names alone cannot select Balanced. An estimated game label never starts recording, the overlay, a saved rule or Turbo. Explicit rules and hardware restrictions take priority.

The background controller receives only aggregate GPU percentages and a video flag while adaptive power is active. The service drops data older than five seconds. The desktop worker stops when preview or AutoPilot ends. When a game overlay keeps preview active, stop that preview too. No activity history is saved.

### Session insights

| Pearl · English | فارسی · Amber |
| --- | --- |
| ![Activity and discharge trend](images/insights-en.png) | ![گزارش بار پردازنده و تخلیهٔ باتری](images/insights-fa.png) |

Native previews with simulated readings.

Expand **Session insights** in Performance during Preview or live AutoPilot. Hover over a bar segment or its label to see the CPU range and time spent there. Click to pin the detail, then click again to release it. Light covers 0–10%, Typical covers 11–59% and Heavy covers 60–100%. Durations use minutes and seconds, with hours added for longer periods.

The distribution refreshes about every 15 seconds of valid observations. Missing samples and gaps over eight seconds are excluded. Percentages and whole seconds are rounded separately so each set adds up to its total. These labels describe use and never select a power profile.

In the tray, live AutoPilot keeps updating the session without building dashboard activity packets. Reopening Performance restores recent observations. The display allows two seconds beyond the expected sampling interval, then waits for a new reading. The controller still uses its own five-second GPU freshness check.

**Discharge trend** estimates the percentage points lost per hour from Windows charge readings. The estimate needs at least five minutes and two points of loss. It retains eleven minute-spaced readings in memory. Connecting AC, an unknown level, an increase, a drop of more than one point between consecutive activity samples or a long sampling gap resets the estimate. It does not measure battery health or replace the wattage and remaining-time readings in Battery Care.

**Fast discharge** starts at three or more points lost and an estimated 30 points per hour or more. It clears at 18 or below or on loss of evidence. This can deepen an already enabled brightness reduction. Games, video, fullscreen use and manual display changes retain priority. These thresholds still need real battery validation.

### Display and lighting

Open **Performance → Display & lighting** with AutoPilot stopped. Keep **Adaptive power** on and choose individual features. All three start off. **Preview** shows timing and activity decisions without testing writes or confirming hardware support. Start AutoPilot on Overview to apply eligible choices in the current hardware session.

| English · Pearl | فارسی · Amber |
| --- | --- |
| ![Optional display controls](images/display-en.png) | ![تنظیم نمایشگر و نور کیبورد](images/display-fa.png) |

The examples show two enabled options. Selection indicates permission. Expand the panel during AutoPilot to check what actually applied.

| Option | Behavior after 15 seconds of eligible battery use |
| --- | --- |
| Adaptive brightness | Lower the current brightness by up to 10 points, 20 at 20% charge or below or during fast discharge, or 25 when idle. Use an available level at or above 35%. A dimmer display stays as it is. Adjustments use the same starting value to avoid cumulative dimming. |
| Refresh rate | On a panel above 75 Hz, try 60 Hz only if both modes are listed with matching resolution, color depth, orientation and display flags. A brief blink is possible. Leave this off if you prefer high refresh on battery. |
| Keyboard light | Use the verified keyboard's own 30-second idle timeout. Firmware handles the wake-up. Effects and colors stay intact. |

An exact game match, detected video playback, a likely game or a fullscreen foreground window suspends savings. Detection is sampled and can miss windowed games or software-decoded video. Add a game rule when recognition matters. Reconnecting AC, losing power data, resuming Windows or ending AutoPilot requests restoration. Monitoring and preview never start these controls.

Changes apply to a single internal panel in a local desktop session. Multiple active displays, a changed layout or an uncertain device identity prevent writes, including restoration. RimePilot checks the current value before restoring and defers to detected manual changes for the rest of the session. A forced process exit, failed driver call or disappearing panel can leave a temporary setting behind. Check Windows Display settings and the keyboard timeout in RimePilot if restoration cannot be confirmed.

### Independent fans

**Independent fans** on Overview means the controller has confirmed an AutoPilot session with an Eco or Balanced curve active. Select the badge to open Cooling. The large profile name describes power. The badge describes fan control. Default continues to use laptop firmware while it is the base profile in effect. Turbo stays manual.

Each group uses its own filtered temperature. At that temperature the controller interpolates your two curves separately and requests the higher duty. With stock curves, an 85 °C CPU requests 53% and a 90 °C GPU requests 100%. These percentages are commands. Check RPM for measured rotation. This can be louder than manual Eco and may use more battery. Editing either curve can affect AutoPilot.

Switching power between Balanced and Eco retains both temperature histories and existing fan targets. The regular loop still responds to heat and reduces fan speed gradually as the system cools. No game or thermal guard is required. Missing vendor readings return both groups to firmware control until two consecutive complete samples arrive. Choosing a profile manually restores its own curve. This behavior has been simulated and still needs physical validation with a matching app and service.

### Predictive cooling

The fan badge in **Overview** and the Cooling tile in **Performance** show what triggered the response. Hover or focus the badge for an explanation. **Preview** only simulates power decisions. The service reports cooling activity during AutoPilot control.

| Signal | Behavior in 0.3.5 |
| --- | --- |
| CPU or GPU heating up | At 60 °C or above, two consecutive rises of at least 1 °C per second allow up to two seconds of lead. The slower slope sets the estimate, capped at 4 °C above the measured value. |
| Gradual warming | At 68 °C or above, three consecutive slopes of at least 0.45 °C per second also qualify if the steepest is at most twice the slowest. Use the slowest rate for the same bounded forecast. |
| Sustained heat | After three readings of at least 80 °C, the current reading sets a minimum cooling request. The existing immediate response from 90 °C always applies. |
| Holding fan speed | After a rise or sustained heat ends, hold reductions for two valid samples. A first dip of 1–3 °C ending at 70 °C or higher also holds the current duty for that sample. Increases are still allowed. Normal gradual release then resumes. |
| Post-game cooling | When the last reading or filtered temperature of either processor is at least 70 °C on game exit, defer returning to the base profile. Finish after three valid pairs at or below 65 °C, or at the first cooling tick after 30 seconds. |

These provisional settings govern the response. Hardware limits remain device-specific. Each fan group has its own history. A gap longer than five seconds breaks the trend. Predictions never enter graphs, power decisions or Thermal guard. The separate **Smart Cooling** toggle still adjusts the smoothing of measured rises.

Power restrictions still apply during post-game cooling. A new game, manual profile, stopping AutoPilot or resuming from sleep ends the temporary cooldown. During cooling the existing profile may remain active briefly, including its power limits. Persistent zero RPM can trigger [Safe Recovery](safe-recovery.md). A normal RPM reading cannot establish airflow or cooling effectiveness.

## Set up a game

1. While detection is off, enter the executable filename from Task Manager’s Details tab, such as `ExampleGame.exe`. Use the game itself if the launcher stays open after play. Select **Balanced** or **Eco**, then **Add**.
2. Select **Preview**. Start the game and check the suggested profile before enabling automatic changes. A simple test is to enter `RimePilot.exe` while the dashboard is open. Remove this test rule afterwards.
3. For automatic changes on the verified PT515-51, [enable control](user-guide.md), leave Turbo and turn on **AutoPilot** on Overview. These permissions last for the current session. Preview never grants control.
4. Select **Stop & edit** to release the temporary selection and edit the list. Ending control, exiting the app or losing the client invokes [Safe Recovery](safe-recovery.md). Saved mode preferences survive the game.
5. Choosing a mode, fan setting or GPU overclock manually takes priority. Turn AutoPilot back on to resume. A successful hardware Turbo button activation also takes priority.

The local worker checks process names every three seconds while detection is enabled. It requires two identical observations for changes, including exit. It prefers a matching foreground process, then the current match, then the first running entry. When the current game still matches the foreground executable, the watcher skips the full process snapshot. On focus changes or failed foreground checks it returns to the normal snapshot and priority rules. Switching briefly to another window usually keeps your game active. Scan failure drops the match immediately and retries. The worker sends a rule index to the UI. No executable names go to the administrator helper.

Matching uses the filename alone with ASCII case ignored. Other programs with the same filename also match. Avoid shared launcher and host names. The watcher neither starts games nor reads their memory. Minimized or tray control sessions keep working. Hiding a monitoring-only window to the tray ends Preview when the renderer exits. Starting game tracking explicitly keeps it resident.

## Gaming overlay

![Game monitoring setup in Pearl](images/slint-monitor.png)

1. Set up a rule and select **Preview** or **AutoPilot**. Select **Performance → Gaming overlay** in the Slint build. No hardware control is required.
2. Choose **Compact** for FPS and frame time or **Detailed** for system CPU load, RAM usage and available CPU and GPU temperatures. The detailed strip shows up to 32 foreground samples of mean frame time, rounded to milliseconds and capped visually at 50 ms. Amber starts at 34 ms after rounding. A muted tick indicates missing data. Choose a corner using the monitor icons and check the placement preview. **Hidden** keeps the analysis running without a floating window.
3. Select **Start tracking** and focus your game. Use a windowed or borderless game. The small tool window ignores clicks and stays out of Alt+Tab. Exclusive fullscreen and protected games can prevent overlay display. Focus changes are checked once a second.
4. If the HUD reads **LOCK**, return to the panel. **Allow FPS · UAC** requests a separate read-only frame helper for the matched process. Approve with the same account, then return to the game. Declining keeps system readings available. Inspection and benchmark launches cannot request approval. Windows can [restrict ETW session creation](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-starttracew).
5. Return to the app to review the last session. Choose **Stop tracking** to release capture, then **Clear** to discard the summary. Turning detection off also ends tracking. Minimize or hide to the tray during play to pause dashboard animation. Stop tracking before hiding if you want to release the monitor-only renderer.

### Reading a session

RimePilot uses [PID filtering](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-enabletraceex2) with the Windows [DXGI](https://github.com/GameTechDev/PresentMon/blob/main/PresentData/ETW/Microsoft_Windows_DXGI.h) and [D3D9](https://github.com/GameTechDev/PresentMon/blob/main/PresentData/ETW/Microsoft_Windows_D3D9.h) providers. It samples application Present starts, skipping DXGI test calls. This measures submission cadence. Displayed frames, dropped frames, frame generation and input latency require different data. Native Vulkan and OpenGL can have no matching events. Missing readings stay blank or show a dash.

- The HUD shows the latest batch. The panel divides the total interval count by summed duration in seconds for **Avg FPS**. **Avg ms** is the mean interval. **P99** gives the upper edge of the millisecond bucket containing the 99th percentile after 100 intervals. The final counter counts intervals longer than 33.333 ms. Long gaps over two seconds, time away from the game and swaps between chains break the series.
- Hover for the batch values. Click to hold the selection until the next report or click again to release. Toggle **CPU** and **Frames** to compare trends. Frame bars show batch means and cap at 50 ms. The summary retains the measured intervals. CPU and RAM averages cover the system and temperatures show session peaks. Missing sensor readings do not enter the averages.
- **Copy CSV** copies the last 60 foreground samples with sample number, interval count, summed microseconds, usage percentages and temperatures. No game names or process IDs are copied. The next tracked process replaces the previous summary. Exiting clears this in-memory history.
- The worker considers the busiest of up to eight chains per batch, queues at most 4,096 events and reports up to 1,800 intervals per batch. Trace buffering delays updates. Very high rates, event loss, brief focus changes or games with multiple render surfaces can skew the results. Use the panel as a diagnostic guide.

## RGB Studio

[View the lighting controls in Persian](images/slint-lighting-fa.png)

![Dusk palette preview in Persian](images/slint-rgb-fa.png)

Under **Lighting**, use **Static** and open **RGB Studio**. Try Aurora, Dusk, Pearl or Grove. Choose a zone and customize its color using the picker or hex entry. **Fill all** repeats the selected color. **Gradient** blends between zones 1 and 4. **Reverse** flips the order. **Revert all** reloads the current colors. Zone order stays left to right in Persian.

Drafts are temporary. During verified hardware control, **Apply palette** sends one validated four-color request and updates only the supported zones. A failed write restores the previous settings and attempts a hardware replay. A driver failure can prevent full physical restoration. Animated firmware effects retain the separate effect controls. In monitoring mode all palette edits are previews.

## Power and cooling

- Balanced rules use Eco while the controller power gate is closed, including battery power or unknown AC. The gate requires AC and at least 40% charge when charge is known, then closes below 30%. After the gate reopens, Smart Profiles waits for five seconds of stable eligibility. Eco rules stay Eco. The normal Balanced profile retains your existing GPU preference. Game rules cannot request Turbo.
- **Cooling → Smart Cooling** changes only how the current Balanced or Eco curve responds to a rise. Every two seconds each group compares the raw temperature with its smoothed value. At or above the curve start with a gap of at least 6 °C, the update uses 60% of the difference instead of 25%. The 90 °C immediate response, maximum duty, down-ramp and sensor fallback still apply. The session switch does not rewrite your curves. Default, manual fans and Turbo keep their usual behavior.
- When connected to power, the gauge displays a plug. **Charging** and its Smooth animation use the Windows charging flag. **Plugged in** alone does not imply battery charging.

## Global shortcuts

Enable **Performance → Global hotkeys** after starting control. Hold **Ctrl + Shift** and press one key. These are manual profile changes, including when the window is hidden.

| Key | Mode |
| --- | --- |
| F6 | Default |
| F7 | Eco |
| F8 | Balanced |
| F9 | Turbo, subject to the normal capability and power checks |

Registration is all or nothing. If Windows refuses a shortcut, the set is released. Disable the switch or end control to unregister. The app ignores shortcuts during pending writes or access confirmations.

## Share rules

Select **Import / export → Copy rules**. The clipboard contains a JSON list of executable names and modes. Review the names before sharing. Paste JSON into the field and select **Replace from JSON** to replace the entire list. An empty list clears it. Copy the original first if you need a backup.

```json
[["ExampleGame.exe","balanced"],["Puzzle.exe","eco"]]
```

A list may contain up to 32 unique filenames, each at most 120 UTF-8 bytes. The JSON limit is 16 KiB. Paths, wildcards, invalid modes and duplicates are rejected. Only the rule list is portable. Existing manual presets, keyboard settings, permissions and device curves stay separate. See [settings](settings-file.md) for storage.

## Field checks still required

On a dedicated PT515-51, record the initial fan modes and active Windows power plan. Check Preview first with no games and Adaptive power on. Then use an exact executable and repeat with AutoPilot. Compare AC loss, a brief reconnect and stable AC. Observe natural heat and cooling with the guard off and at each preset. Compare controller readings, actual fan behavior, power-plan restoration and the displayed reason. Check that the original mode survives game exit, a manual shortcut takes priority and a resumed session waits for fresh readings. Use the automated mocks for missing sensors and failed writes.

Check Compact, Detailed, Hidden, all corners, high DPI and Alt+Tab on windowed DXGI and D3D9 titles. Compare a repeatable scene to an independent Present interval recording. Repeat with denied and approved frame access, minimized and tray states. Check exclusive fullscreen fallback, a second PID, disconnect and resume. Compare process group CPU, private working set and GPU time with tracking off, hidden and detailed. Confirm static colors on each physical zone, including a device with a partial zone mask.

On a verified laptop, compare Preview against a real game launch and exit. Check two games and focus changes, independent fan and power plan readings on AC and battery, manual override, tray exit, sleep and resume. Test shortcut conflicts with your games. Measure costs with detection on and off using the [validation procedure](performance-validation.md). Do not use loopback or mock results as evidence of physical cooling performance.

## Dashboard work during a game

With Preview or AutoPilot active, RimePilot checks the matched executable against the foreground window at the normal sampling interval. When the game rectangle contains the dashboard, new chart geometry, decorative fan rotation, charging pulses and live report rebuilding pause. The renderer also defers formatting sensor labels and publishes the latest readings when the dashboard becomes visible. Sampling, the optional overlay and the controller continue independently. Alt-Tab or exposing any part of the window resumes drawing at the next sample. Quick panel stays live. A transparent window can still count as covering the dashboard because the check uses rectangles. No pixels or game content are read. Detection off keeps the regular dashboard behavior.

To verify on a real game, add its exact filename, use Preview and check both full and partial coverage. Switch to the dashboard, check recent samples and repeat with the dashboard on another display. Compare tracking off, tracking on with the HUD hidden, and the visible HUD separately. The synthetic covered run bypasses the foreground check and does not measure game impact.
