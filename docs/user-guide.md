# User guide

RimePilot starts in English and remembers your choice of English or Persian. It opens in read-only monitoring mode. On a matching device, **Enable hardware control** starts a separate session. References to restoring settings at startup mean the start of that session. The guide below also documents the classic controls. See [dashboard overview](../README.md#dashboard).

**Windows release 0.3.1** See the [native guide](../prototypes/slint/README.md#try-it) for Pearl, the three motion levels, temperature charts and tray behavior. On a verified PT515-51 with restricted sensor access, **Read sensors** requests a read-only helper. End that session before choosing **Enable control**. Selecting **Auto** in the performance banner hands both fan groups to firmware.

Choose [Quick panel](../prototypes/slint/README.md#quick-panel-and-window-settings) next to Customize or from the native tray menu. **Ctrl + Shift + M** switches views. **Esc** returns to the dashboard. The pin toggles always-on-top behavior until the renderer exits. Customize the card order and battery visibility from Overview. Monitoring stays available without approval. Live mode shows the permitted profile switches. Under Settings, turn off **Remember window** to forget placement, or opt into **Start at sign-in** for tray-only startup.

On PT515-51 enable **Settings → PredatorSense key** and **Close to tray** to [use the dedicated button](predatorsense-button.md). To fetch a stable release, choose **Check for updates** in Settings. [Installation and rollback](installation.md#updating) explains file verification.

Open **Settings → Quick start** to revisit language, motion and minimizing to the tray. Changes here apply immediately. **Check compatibility** opens the System page. On PT515-51, **Cooling → Fan layout** shows both fan groups and available speeds.

Each preset in native **Settings** previews its own background and two accent colors. Selecting one applies it immediately. **Custom** opens Theme Studio with a draft. In **Cooling**, hover a curve point to see its temperature and duty, then use the arrow keys to fine-tune it. The curve remains a preview until explicitly saved with control enabled.

Choose **Overview → Customize** to arrange cards, or **Settings → Theme Studio** to edit colors. Use **Gallery & Mica** to keep up to three themes or preview the Windows backdrop. All three tabs share a draft. Use **Save changes** to apply it or Escape to cancel. Choose **Gaming** in Theme Studio for bold English and Persian headings and angular instrument readings. Select **Smooth** for pointer-following light, **Standard** for a centered fade or **Lite** to disable the effect. [See the layout and theme guide](../prototypes/slint/README.md#personalize-the-dashboard).

**To enable control in Slint**, open the app normally. Choose **Enable control**, close competing utilities and select **Continue** in the on-screen guide. Approve Windows using the same account. Wait for the device check and the **End control** button before changing a profile. Choose **Cancel** or press Escape in the guide to keep monitoring. Direct administrator launch shows instructions and exits. Inspection mode cannot request control.

Under **Performance**, add an executable and choose **Preview** to check detection. [Game profiles and shortcuts](gaming.md) covers automatic changes, Smart Cooling, power requirements and manual override.

For [frame timing and the overlay](gaming.md#gaming-overlay), start Preview and open **Performance → Gaming overlay**. For [RGB Studio](gaming.md#rgb-studio), select Static and open the studio from the Lighting header.

Under **Lighting**, select a physical zone from left to right, drag on the saturation and brightness field and hue strip, choose a swatch or type a six-digit hex color. Select **Apply color** for each zone before moving on. **Reset** returns to the current color. Color-based effects have a single color control. Wave and Shift generate their own colors. Monitoring mode offers a local illustration.

![Keyboard color picker in Persian](images/slint-lighting-fa.png)

Under **System**, compare detected features, review the profile and check battery health. **Review report → Copy report** copies a local JSON summary for a support request. Add your exact model manually if the report has no profile ID. Check the contents before posting.

In the Slint desktop, use **Ctrl+K** to find a page or **Overview → Analyze** to enlarge the chart. Scroll over the plot to change the live window. Hover to inspect, click to pin, then use the left and right arrows to move between observations. Press Esc to clear a pin or exit analysis. The saved dashboard range is independent of analysis zoom.

In the native preview, waking Windows starts a new chart history. CPU load appears after a fresh interval. Minimize pauses sampling. To release dashboard memory while monitoring, hide it to the tray. See [measurements and limitations](performance-validation.md).

- [The window](#the-window)
  - [Monitoring](#monitoring)
  - [Window controls](#window-controls)
  - [Fans](#fans)
  - [Performance](#performance)
  - [Keyboard](#keyboard)
  - [System](#system)
  - [Status line](#status-line)
- [Modes in detail](#modes-in-detail)
- [Hardware buttons](#hardware-buttons)
- [Tray icon](#tray-icon)
- [How settings are kept](#how-settings-are-kept)
- [Command line](#command-line)
- [Troubleshooting](#troubleshooting)

The dashboard hides unavailable controls. The classic fallback greys them out. The live controller is limited to the model in the [support matrix](device-support.md).

## The window

### Monitoring

The dashboard displays Windows CPU usage, physical RAM used and total in GiB, battery percentage and power source. CPU load needs two samples. A dash means no measurement. The two 60-second graphs cover the whole system. Hover over a graph to see the nearest recorded sample. Click to pin the timestamp and click again to release it. Use Tab and arrow keys to explore samples, Home or End to jump and Esc to clear. Hover or click the battery dial for the observed charge range. The bolt indicates AC power.

On a PT515-51, the standard-user reader checks the fan layout and temperature sensors. When both the layout and Windows access permit it, you also see the following readings.

- **CPU, GPU and System**: temperatures in °C.
- **CPU fan, GPU fan, Fan 3**: speed in RPM and the fan's real **duty cycle**
  (how hard it is driven, 0–100 %). On the PT515-51, "GPU fan" and "Fan 3" are the two fans on
  the GPU side.

The dashboard refreshes readings every two seconds while visible. Hiding or minimizing pauses display polling. Active fan curves, power checks and button monitoring continue in the helper. Expand **Temperature history** to compare CPU and GPU lows, averages and peaks over one or five minutes. Missing samples leave gaps. All history stays in memory.

**Feature detection** and **More hardware features** show the firmware responses. A successful check records a readable feature. Control still requires a verified profile and a separate approved session. Other recognized Acer families receive a single inventory check per monitoring session. Recognized ASUS laptops can also report the presence of the Windows System Control Interface device. **Retry sensors** repeats the read-only check after a failure.

### Window controls

Use the top-right buttons to minimize, maximize or restore, and close. Drag the logo or empty header space to move the window. Double-click it to maximize or restore. The Quick panel has its own restore button. Classic mode and older WebView2 runtimes keep the Windows title bar. In the browser demo, desktop buttons explain that they require the native app.

### Fans

- **Auto / Max / Custom**, separately for the CPU fan and the GPU fans.
  - *Auto*: the firmware's own curve.
  - *Max*: full speed.
  - *Custom*: the fixed duty set with the slider. The slider only acts while Custom is selected.
- **CoolBoost**: Acer's stronger Auto curve. It only matters while the fans are on Auto.

Choosing a fan mode by hand ends Turbo, Balanced or Eco, since those set the fans themselves.

All percentages are real duty cycles. The firmware's own "custom %" isn't (60 % runs the CPU fan
at about 35 %), so RimePilot converts through a table measured on the PT515-51. The value in
Monitoring shows what the fan really does.

### Performance

- **Turbo / Balanced / Eco**: performance modes, at most one at a time. Click the lit one again to
  turn it off. See [Modes in detail](#modes-in-detail).
- **GPU OC**: NVIDIA overclock level, Normal, Faster or Turbo. The firmware supplies the clock
  offsets.
  - Choosing *Turbo* here switches Turbo mode on: the firmware treats the two as the same thing.
  - Outside Turbo mode the GPU tops out at Faster.
  - Overclocking pauses on battery (see [Battery rule](#battery-rule)).
- **LCD overdrive**: faster pixel response on the panel, less ghosting.
- **GPU mode**:
  - *Hybrid (Optimus)*: the Intel GPU drives the screen and the NVIDIA GPU works on demand.
    Longer battery life.
  - *Discrete only*: the NVIDIA GPU drives the screen directly. Best game performance.

  The firmware applies the change at the next restart. RimePilot asks first: switch and
  restart now, switch and restart later, or cancel and keep the current mode. The note next to the box shows the running mode, or "Restart to switch
  to …" while a change is pending.

### Keyboard

- **Effect**:
  - *Static*: one color per zone. Click a **Zone** button to pick each. The window shows the
    zones the keyboard has (up to 4; the PT515-51 has 3).
  - *Breathing*, *Neon*, *Wave*, *Shifting*, *Zoom*: firmware animations.
- **Direction**: for Wave and Zoom.
- **Brightness**: 5 steps. **Speed**: 1–9, for the animated effects.
- **Effect color**: for Breathing, Neon and Zoom.
- **Win key**: unchecked locks the Windows and Menu keys, so a stray press can't throw you out of
  a game. This is the firmware's own lock. If your Win key ever stops working, check this box
  first.
- **Backlight off when idle**: turns the keyboard backlight off after 30 s, 1 min or 2 min
  without typing, or *Never*. It comes back on at the next key press.

### System

- **Boot animation and sound**: the Predator logo animation and sound at power-on.
- **USB charging when off**: keeps the USB ports powered while the laptop is off, for charging a
  phone. It stops when the battery falls to the chosen level (10, 20 or 30 %), so
  there is always charge left to start the laptop. *Off* disables it.

### Status line

In the dashboard a toast confirms changes. In the classic window the bottom line confirms each change ("Win key on", "GPU mode Discrete only after the next
restart", …) or shows an error. While Balanced or Eco runs, it shows what the fan curve is doing:
`Fans: CPU 55% (85 °C), GPU 19% (72 °C)`. These are the duty each fan group was given and the
smoothed temperature driving it.

## Modes in detail

### Turbo

- **What it does:** Turbo LED on, the firmware's turbo flag set, all fans at Max, GPU overclock at
  its Turbo level.
- **Turning it off** restores the fan modes, custom speeds and GPU level you had before.
- **The physical Turbo button** does the same, see [Hardware buttons](#hardware-buttons).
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
- **Ending control** releases the app’s active Balanced, Eco or Turbo profile. The helper checks Auto on all three fan slots. Manual fan modes stay in place. Choose Auto first to release manual fan control.
- **In Slint**, select **End control** to keep monitoring, or choose **Exit** in the tray to quit. Hiding keeps the session running.
- **After interruption**, the next approved control connection may perform cleanup only. Check the readings before enabling control again. See [Safe Recovery](safe-recovery.md) for incomplete recovery and device errors.

On the dashboard, open Cooling, choose Balanced or Eco and drag a point or use arrow keys. Use Save curve to apply. The curves can also be edited in the [settings file](settings-file.md#fan-curves).

### Battery rule

Like PredatorSense:
- **On battery or below 30 %:** overclocking and Turbo stop. The GPU goes to Normal and Turbo
  turns off.
- **On AC with at least 40 %:** overclocking comes back.

The status line, or a tray notification if the window is hidden, says when this happens.

The active helper checks power approximately once per second and checks again when an overclock is requested. Unknown AC status blocks overclocking. A new session starts with the 40% threshold when the percentage is available. If Windows reports AC without a battery percentage, the AC status governs eligibility.

## Hardware buttons

- **Turbo button**: the firmware handles this button itself and flips its turbo flag and GPU
  level. RimePilot asks the firmware to report each press. It then adds the rest: the Turbo
  LED and the fans at Max. If the firmware won't report presses, the app checks the flag once a
  second instead. You can switch this off with **Watch Turbo button** in the tray menu (shown on
  laptops whose firmware has the turbo flag).
- **PredatorSense button**: opens the window, or hides it if it is already in front. To make it
  start RimePilot when the app is closed, see [PredatorSense button](predatorsense-button.md).

## Tray icon

Click the icon beside the clock to reopen the window. Windows may put it under the hidden icons arrow. Hover to see whether control is locked, read-only or running a performance mode. Right-click to open the full dashboard, hide the window or exit. During a hardware session the menu also offers the Quick panel, mode switches and, where available, Turbo button monitoring.

**Settings → Window & system tray** controls the dashboard.

- By default **Close** hides the window and **Minimize** keeps it in the taskbar. Both behaviors are configurable. Use **Exit** to stop the session.
- **Remember window size** restores the normal dimensions or maximized state. **Reset window** centers a standard-sized window on the current display. The Quick panel has its own size and stays on top.
- With the dashboard focused, press **Ctrl + ,** for Settings, **Ctrl + Shift + H** to hide to tray and **Ctrl + Shift + M** for Quick panel during a hardware session. **Esc** returns from Quick panel.
- The dashboard keeps its choices in `appearance.json` and window dimensions in `window.json` beside the hardware settings file. The classic fallback retains its fixed control layout.

## How settings are kept

- **Where:** your choices are saved to `%APPDATA%\RustyPredator\profiles\acer-pt515-51\settings.ini` on every change.
  See the [settings file reference](settings-file.md).
- **When they're applied:** on an approved control connection with no pending cleanup, and after a successful capability check on resume.
- **No settings file yet:** the controller reads the current configuration. Eco recovery and event subscriptions can still change system state. Use `--inspect` for read-only access.
- **Settings the firmware keeps itself:** LCD overdrive, boot animation and USB charging. These
  can also be changed in BIOS setup or Acer Care Center, so the app reads them from the firmware
  at start and after sleep instead of overwriting them. They are only written when you change
  them in the window.

## Command line

```
RimePilot.exe --identify       print device JSON without firmware calls
RimePilot.exe --inspect        monitoring and compatibility with controls disabled
RimePilot.exe --classic        classic controls on a supported model
RimePilot.exe                  open the window (and the tray icon)
RimePilot.exe --hidden         start in the tray only
RimePilot.exe --toggle         show or hide a running instance, or start with the window open
RimePilot.exe --status FILE    write a read-only hardware report to FILE
```

Starting the dashboard again brings it to the front. A second `--hidden` launch leaves the existing window alone. The `--inspect` viewer runs separately and has its own read-only tray icon.

`--status` is safe to run any time. It only reads: detected features, all sensors, fan modes, the
raw firmware values. Run it from a normal command prompt. Some Acer readings may be unavailable. Review the report before sharing.

## Troubleshooting

### Debug log

Create an empty file named `debug` (no extension) in `%APPDATA%\RustyPredator` and restart RimePilot. It then writes button events and decisions to `debug.log` in the same folder. Delete
`debug` to stop.

### Common problems

- **The Windows key does nothing.** The firmware's Win key lock is on. Check **Win key** in the
  Keyboard section. On the PT515-51 the firmware turns the lock on after a full shutdown (a
  restart keeps it off). Enable control to restore saved settings after signing in.
- **Waiting for Windows.** Look for a Windows approval prompt. After approval, an unavailable helper or a hardware timeout is reported in the dashboard. Close any other RimePilot control or sensor session and check fan and power state before retrying.
- **Access denied.** Launch the UI normally and use **Enable hardware control** only on the identified model. Approval from a different account is refused.
- **Fans change back by themselves.** Another fan tool (PredatorSense, NitroSense, FanControl, …)
  is running too. Close it; see
  [Coming from PredatorSense](installation.md#coming-from-predatorsense).
- **Eco says "GPU clock cap not applied".** `nvidia-smi` is missing or the driver refused. The
  CPU and fan parts of Eco still work.
- **GPU mode doesn't change.** It only switches at the next restart. The note next to the box
  says when a change is pending.
- **No thermal readings.** Windows may restrict Acer access, the firmware may be busy or no verified map exists for this model. Check the message under Monitoring. You can continue using the Windows graphs without enabling control.
- **The tray icon is missing.** Windows may have hidden it in the overflow area (the `^` arrow
  next to the clock). If Explorer restarted, the icon is added again automatically.
