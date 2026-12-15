# User guide

Open RimePilot normally. Choose **فارسی** in the header to switch languages. Defaults are English, Pearl and Smooth. Choose your session profile and Windows startup behavior separately on [first run](windows-service.md#first-run). Open [installation and updates](installation.md) for setup and upgrade instructions.

## The window

- **Overview** shows Windows CPU, memory and battery data. Hover a chart to see a timestamp and click to pin it. Use **Analyze** to zoom. **Compare halves** splits the displayed time at its midpoint. The right half is newer. Each average uses valid samples only. Change compares the rounded averages in percentage points (pp) or °C. A missing half leaves the difference blank (—). See the [interactive dashboard guide](native.md#smooth-interactions).
- **System** opens [Device compatibility](device-support.md#device-compatibility). Check **Status** for your model and driver, **Hardware** for individual features and **Controls** for verified settings. Missing readings appear as a dash. **Read sensors** requests a read-only helper on supported machines. End that session before choosing **Enable full control**.
- **Enable full control** requires a verified PT515-51. Full setup uses the [installed service](windows-service.md). Portable asks for Windows approval each session. Close competing fan controllers first. Saved hardware settings can take effect immediately. See [Safe Recovery](safe-recovery.md).
- **Cooling**, **Performance** and **Lighting** show options for the selected hardware. See [pages](native.md#native-pages), [game profiles and RGB Studio](gaming.md) and [settings](settings-file.md).
- Choose **Default**, **Eco**, **Balanced** or **Turbo** on **Overview**. Hover or focus a profile to learn what it does. The separate **AutoPilot** switch uses Eco on battery. On stable AC, it follows CPU and RAM load, CPU and GPU temperatures and optional game rules. Turn it off to return to your base profile. Select a manual profile to take over. Open the sliders beside the switch to customize and preview [game, power and thermal rules](gaming.md#smart-profiles-20).
- **[Independent fans](gaming.md#independent-fans)** on Overview means AutoPilot follows the higher of the Eco and Balanced fan requests at each group's temperature. Reducing power keeps cooling active. Select the badge to open Cooling. **Smart Cooling** separately controls how quickly fans respond to heat spikes.
- **[Predictive cooling](gaming.md#predictive-cooling)** responds to repeated temperature increases. Hover the fan badge for the current reason. After a hot game the fans can keep following the curve for up to 30 seconds. Turning off AutoPilot cancels the wait.
- Open **Performance → [AutoPilot priority](gaming.md#autopilot-priority)** to adjust how quickly AutoPilot responds to sustained demand on AC. Start with **Standard**. During a session, choose **Power decisions** to see what changed and why.
- **[Activity](gaming.md#activity-and-graphics)** in Performance shows estimated use, GPU load and dedicated memory during preview or AutoPilot. A game rule takes priority over an estimate. Use **Preview** to check the readings without changing hardware.
- Expand **[Session insights](gaming.md#session-insights)** during Preview or AutoPilot to review CPU load and battery discharge. Hover over a bar segment or its label for the range and duration. Click to pin the detail. Fast discharge can lower adaptive brightness further if you opted in.
- **[Display & lighting](gaming.md#display-and-lighting)** lets you opt into battery-only brightness, refresh and keyboard savings individually. Start with brightness and the keyboard timer if you want to keep the display at its normal refresh rate.
- **Ctrl+K** searches commands in English and Persian. **Ctrl+Shift+M** opens the [Quick panel](native.md#quick-panel-and-window-settings). **Esc** returns to the dashboard. **Ctrl+Shift+H** hides it to the tray.
- Choose **Close to tray**, **Minimize to tray** or **Start at sign-in** in Settings. Right-click the [tray icon](native.md#tray-menu) for readings and preset shortcuts during control. Choose **Exit** to stop the session. On a PT515-51 you can also [enable the PredatorSense button](predatorsense-button.md).

If Windows asks for permission to read Acer sensors, open **System → Read sensors** and review the Windows prompt. After three complete readings, the panel confirms the CPU and GPU temperatures and all three fan speeds. An incomplete reading resets the count. The check never applies profiles. Use **End sensor access** to return to regular monitoring. See the [repeatable sensor check](device-support.md#read-only-field-check).

### Inspect one instant

Hover either mini chart to line up both readings at the same sample. The vertical guide marks the time and the horizontal guide marks the selected value. Click to pin. With the chart focused, use the arrow keys to step through samples and Esc to release the pin. A missing value has no horizontal guide.

| Pearl · English | فارسی · Amber |
| --- | --- |
| ![Pinned CPU and memory sample](images/charts-109-en.png) | ![نمونهٔ ثابت روی نمودارهای پردازنده و حافظه](images/charts-109-fa.png) |

Native chart previews with simulated measurements.

## Personalize the dashboard

Open **Settings → Dashboard layout**. Everyday restores the standard card order. Battery puts the charge dial first. Gaming puts the GPU first, hides the battery widget and starts with thermal history. These layout presets only change what you see. In **Theme Studio**, swap the two accents or choose **Base colors** to restore the palette while keeping font and density. Preview changes before saving. Escape discards the draft.

## Modes in detail

**Default** returns both fan groups to firmware control. The default software curves below can be customized in Cooling.

### Turbo

- **What it does:** Turbo LED on, the firmware's turbo flag set, all fans at Max, GPU overclock at
  its Turbo level.
- **Turning it off** restores the fan modes, custom speeds and GPU level you had before.
- **The physical Turbo button** does the same, when enabled on a supported controller.
- **It needs AC power**, see the [Battery rule](#battery-rule).

### Balanced

Full performance: CPU boost and your GPU level stay. The fans follow a quiet software curve:

| Temperature | Fan duty |
|---|---|
| below 60 °C | off |
| 60 °C | 10 % |
| 70 °C | 16 % |
| 80 °C | 32 % |
| 87 °C | 62 % |
| 92 °C and above | 100 % |

### Eco

Lower power and less heat:
- **CPU:** Turbo Boost is turned off through a power plan named **RimePilot Eco**. It is a
  copy of your plan with only that setting changed, so your own plan is never modified. When Eco
  ends, the helper restores the previous plan if the Eco plan is still active. If the helper
  stops unexpectedly, the next approved control session attempts [recovery](safe-recovery.md).
- **GPU:** the overclock goes to Normal, and the GPU clock is capped at 1000 MHz through
  `nvidia-smi` (configurable, see [settings file](settings-file.md)).
- **Fans:**

| Temperature | Fan duty |
|---|---|
| below 65 °C | off |
| 65 °C | 7 % |
| 75 °C | 16 % |
| 85 °C | 35 % |
| 90 °C and above | 100 % |

### How the fan curves behave

- **Each fan group follows its own chip:** the CPU fan follows the CPU temperature, the GPU fans
  follow the GPU temperature.
- **Short spikes are ignored.** Temperatures are smoothed over about 8 seconds, so starting an app
  doesn't spin the fans up. At 90 °C and above the raw temperature is used, with no delay.
- **Speeds drop gradually,** at most 10 % per 2 seconds. Small decreases are ignored.
- **Fans stop only 3 °C below their start temperature,** so they don't flap on and off.
- **Sensor loss** returns both groups to Auto. Curves wait for two consecutive valid CPU and GPU temperature samples before resuming.
- **Ending control** releases the app’s active Balanced, Eco or Turbo profile. The helper checks Auto on all three fan slots. Manual fan modes stay in place. Choose Default first to release manual fan control.
- **In Slint**, select **End control** to keep monitoring, or choose **Exit** in the tray to quit. Hiding keeps the session running.
- **After interruption**, the next approved control connection may perform cleanup only. Check the readings before enabling control again. See [Safe Recovery](safe-recovery.md) for incomplete recovery and device errors.

On the dashboard, open Cooling, choose Balanced or Eco and drag a point or use arrow keys. Use Save curve to apply. The curves can also be edited in the [settings file](settings-file.md#fan-curves).

### Smart Battery Care

The development dashboard shows a lightning bolt while Windows reports active charging. A plug means AC power is connected. A check means 100% on AC with no charging flag. On battery power the cell shows the remaining level and turns red at 15% or below. A dash means the level is unavailable. These indicators describe charge, separate from the health estimate.

Click **Battery Care** on Overview or search for **battery** with **Ctrl + K**. The panel shows ten minutes of battery power, an estimate of time left when discharging and a hint when draw rises. Choose **Charge** to review the last hour or **Health** for 30 days. See [battery history and hardware charge limits](battery-care.md) for availability and confirmation steps.

### Battery rule

- **On battery or below 30 %:** overclocking and Turbo stop. The GPU goes to Normal and Turbo
  turns off.
- **On AC with at least 40 %:** overclocking comes back.


The active helper checks power approximately once per second and checks again when an overclock is requested. Unknown AC status blocks overclocking. A new session starts with the 40% threshold when the percentage is available. If Windows reports AC without a battery percentage, the AC status governs eligibility.

## Command line

| Option | Effect |
| --- | --- |
| `--inspect` | Isolate the dashboard and block hardware control |
| `--quick`, `--hidden`, `--toggle` | Open the compact panel, start in the tray or toggle the main window |
| `--fa`, `--theme=0` through `--theme=6` | Choose Persian or a base palette |
| `--smooth`, `--standard`, `--light` | Select Smooth, Standard or Lite |
| `--skia` | Use Direct3D through Skia |
| `--identify` | Print device identity JSON to redirected output |
| `--status report.txt` | Write a read-only hardware report. Review for personal information before sharing. |

## Troubleshooting

If temperatures are missing, confirm the model and sensor access in System. If the graphics driver cannot open the dashboard, try `RimePilot.exe --skia`. For unsupported models, start in inspection mode and review the [support checklist](device-support.md). If a session ends unexpectedly, follow the [recovery guide](safe-recovery.md#if-something-goes-wrong).
