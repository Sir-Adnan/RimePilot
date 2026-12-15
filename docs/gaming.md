# Game profiles in the native Windows app

Open **Performance**. Game detection, global shortcuts and Smart Cooling start off. You can try detection without granting administrator access.

## Smart Profiles 2.0

![Smart Profiles in Pearl](images/slint-gaming.png)

[View the Persian layout in Amber](images/slint-gaming-fa.png)

Select **Off** to edit. Click a saved game's profile to switch between Balanced and Eco. The two optional rules start off and are saved per model. The first can run with an empty game list. The second requires a Balanced game rule.

| Condition | Result during Auto-apply |
| --- | --- |
| Battery Eco on, no matching game | Keep your previous profile on eligible AC. Use Eco when the power gate closes. No process watcher starts with an empty list. |
| Eco game | Keep Eco on AC and battery. |
| Balanced game | Use Balanced while the power gate allows it. Switch to Eco if it closes, even with Battery Eco off. |
| Thermal guard at 85 or 90 °C | Three consecutive readings at or above the chosen threshold on either processor trigger Eco limits with the Balanced fan curve. Wait for ten consecutive readings with both sensors at or below 77 or 82 °C respectively before following power again. |
| Game closes | Follow Battery Eco if enabled. Otherwise restore the pre-game selection immediately. |
| Manual profile, fan, overclock or successful Turbo key change | Pause automatic changes in Preview. Selecting Auto-apply again starts from the new selection. |

These are switching preferences, separate from firmware protections. The temperature shown beside Thermal guard is the higher of two valid vendor readings. A Windows-only GPU temperature cannot trigger the rule. A gap over five seconds, resume or missing sensor breaks a streak. An active thermal limit stays latched through an outage while the fan controller falls back to firmware Auto. The guard stops when the Balanced rule ends. Smart Cooling remains independent.

Preview uses available readings at dashboard cadence. It can miss changes while minimized. Auto-apply requires explicit control and uses the helper’s existing two-second cooling loop and one-second power checks, including in the tray. Its counters start fresh. The header shows the suggestion or the confirmed decision. To pause, choose Preview. To release and stop detection, choose Off. Neither option undoes a manual override.

## Set up a game

1. While detection is off, enter the executable filename from Task Manager’s Details tab, such as `ExampleGame.exe`. Use the game itself if the launcher stays open after play. Select **Balanced** or **Eco**, then **Add**.
2. Select **Preview**. Start the game and check the suggested profile before enabling automatic changes. A simple test is to enter `RimePilot.exe` while the dashboard is open. Remove this test rule afterwards.
3. For automatic changes on the verified PT515-51, [enable control](user-guide.md), leave Turbo and select **Auto-apply**. These permissions last for the current session. Preview never grants control.
4. Switch to **Off** to edit the list. Both Off and Preview release a temporary selection. Ending control, exiting the app or losing the client invokes [Safe Recovery](safe-recovery.md). Saved mode preferences survive the game.
5. Choosing a mode, fan setting or GPU overclock manually takes priority. Automatic changes pause in Preview. Re-select Auto-apply to resume. A successful hardware Turbo button activation also takes priority.

The local worker checks process names every three seconds while detection is enabled. It requires two identical observations for changes, including exit. It prefers a matching foreground process, then the current match, then the first running entry. When the current game still matches the foreground executable, the watcher skips the full process snapshot. On focus changes or failed foreground checks it returns to the normal snapshot and priority rules. Switching briefly to another window usually keeps your game active. Scan failure drops the match immediately and retries. The worker sends a rule index to the UI. No executable names go to the administrator helper.

Matching uses the filename alone with ASCII case ignored. Other programs with the same filename also match. Avoid shared launcher and host names. The watcher neither starts games nor reads their memory. Minimized or tray control sessions keep working. Hiding a monitoring-only window to the tray ends Preview when the renderer exits. Starting game tracking explicitly keeps it resident.

## Gaming overlay

![Game monitoring setup in Pearl](images/slint-monitor.png)

1. Set up a rule and select **Preview** or **Auto-apply**. Select **Performance → Gaming overlay** in the Slint build. No hardware control is required.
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
- **Cooling → Smart Cooling** changes only how the current Balanced or Eco curve responds to a rise. Every two seconds each group compares the raw temperature with its smoothed value. At or above the curve start with a gap of at least 6 °C, the update uses 60% of the difference instead of 25%. The 90 °C immediate response, maximum duty, down-ramp and sensor fallback still apply. The session switch does not rewrite your curves. Auto, manual fans and Turbo keep their usual behavior.
- When connected to power, the gauge displays a plug. **Charging** and its Smooth animation use the Windows charging flag. **Plugged in** alone does not imply battery charging.

## Global shortcuts

Enable **Performance → Global hotkeys** after starting control. Hold **Ctrl + Shift** and press one key. These are manual profile changes, including when the window is hidden.

| Key | Mode |
| --- | --- |
| F6 | Auto |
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

On a dedicated PT515-51, record the initial fan modes and active Windows power plan. Check Preview first with no games and Battery Eco on. Then use an exact executable and repeat with Auto-apply. Compare AC loss, a brief reconnect and stable AC. Observe natural heat and cooling with the guard off and at each preset. Compare controller readings, actual fan behavior, power-plan restoration and the displayed reason. Check that the original mode survives game exit, a manual shortcut takes priority and a resumed session waits for fresh readings. Use the automated mocks for missing sensors and failed writes.

Check Compact, Detailed, Hidden, all corners, high DPI and Alt+Tab on windowed DXGI and D3D9 titles. Compare a repeatable scene to an independent Present interval recording. Repeat with denied and approved frame access, minimized and tray states. Check exclusive fullscreen fallback, a second PID, disconnect and resume. Compare process group CPU, private working set and GPU time with tracking off, hidden and detailed. Confirm static colors on each physical zone, including a device with a partial zone mask.

On a verified laptop, compare Preview against a real game launch and exit. Check two games and focus changes, independent fan and power plan readings on AC and battery, manual override, tray exit, sleep and resume. Test shortcut conflicts with your games. Measure costs with detection on and off using the [validation procedure](performance-validation.md). Do not use loopback or mock results as evidence of physical cooling performance.

## Dashboard work during a game

With Preview or Auto-apply active, RimePilot checks the matched executable against the foreground window at the normal sampling interval. When the game rectangle contains the dashboard, new chart geometry, decorative fan rotation, charging pulses and live report rebuilding pause. The renderer also defers formatting sensor labels and publishes the latest readings when the dashboard becomes visible. Sampling, the optional overlay and the controller continue independently. Alt-Tab or exposing any part of the window resumes drawing at the next sample. Quick panel stays live. A transparent window can still count as covering the dashboard because the check uses rectangles. No pixels or game content are read. Detection off keeps the regular dashboard behavior.

To verify on a real game, add its exact filename, use Preview and check both full and partial coverage. Switch to the dashboard, check recent samples and repeat with the dashboard on another display. Compare tracking off, tracking on with the HUD hidden, and the visible HUD separately. The synthetic covered run bypasses the foreground check and does not measure game impact.
