# Settings file

RimePilot keeps your choices in **`%APPDATA%\RimePilot\profiles\acer-pt515-51\settings.ini`**, as plain `key=value`
lines. The hardware helper writes it on changes, so you rarely need to touch it. Editing by hand is
useful for the Eco GPU cap. Curves are also editable in Cooling. The device folder is selected by an exact, built-in model key. Family names and free-form BIOS values cannot create hardware paths.

The regular tray imports native UI preferences, window placement, key choice, saved looks and game rules from `%APPDATA%\RustyPredator` once. Existing destination files take priority. A successful pass writes `.preferences-v1`. The app skips unrelated files and browser-only preferences. The import retains original files and retries incomplete copies at the next normal launch. Inspection and benchmarking skip the import.

Only an approved PT515-51 control session imports a hardware profile. Under restricted user rights the helper checks the current model file, the previous model file, then older single-file settings. A deletion marker prevents reactivating a deleted profile. Empty, oversized (over 64 KiB), unreadable or non-UTF-8 files stop activation. Recovery can still find the previous power plan record. Keep the old directory until you have checked the new profile and completed any pending recovery.

The PT515-51 listener stores one byte in `pt515-51-key-v1` under the same user directory. Only an explicit enable persists a byte of 1. Checking updates is manual. Downloads are kept separately in `%LOCALAPPDATA%\RimePilot\Updates`.

The native dashboard stores physical screen coordinates, logical width and height, and a maximized bit in `slint-window-v1.txt` beside the UI preferences. Turning off **Remember window** replaces these values with `off`. Inspection uses a separate `slint-window-inspect-v1.txt`. The panel never stores its own bounds. Benchmarks skip these files. Sign-in registration uses a separate current-user Windows [startup entry](installation.md#start-at-logon).

Native [Theme Studio](native.md#personalize-the-dashboard) stores the chosen look and card layout in `%APPDATA%\RimePilot\slint-studio-v1.txt`. The first line holds the RP1 theme code. The second line records one of six card orders and switches for GPU first, hidden battery and initial temperature history. The optional next four lines store the local Mica preference and three RP1 slots (a dash marks an empty slot). Older two-line files open with a solid background and empty slots. The renderer replaces this small file on explicit save or preset selection. Malformed files fall back to the selected base and default layout. A different startup base suppresses custom colors for that launch. Benchmarks skip this file. Dismissing Quick start creates a local `slint-welcome-v1` marker beside it on a normal managed launch. The separate first-run screen records completion in `desktop-setup-v1` or `portable-setup-v1`. Inspection and benchmarks skip automatic setup and its markers.

The native [game detection rules](gaming.md) use `game-rules.json` in the same model folder. With both extra rules off, the JSON array holds only filename and mode pairs. Version 0.3.3 also accepts a versioned object like `{"version":2,"games":[["Example.exe","balanced"]],"battery":true,"threshold":85}`. The only threshold choices are 0 (off), 85 and 90. Turning both extra rules off saves the array again for 0.3.2. Export and import transfer only the array. With no game rules, AutoPilot defaults to adaptive power. Loading an empty list never starts control or a game scan.

RimePilot writes version 3 at Standard priority while a display option is selected. It adds the integer `display` from 0 through 7. Add 1 for brightness, 2 for refresh and 4 for the keyboard timer. Version 2 and array files default to zero. Clearing all three options restores the earlier format. Import and export still transfer only game names and modes. The local preferences do not transfer or start AutoPilot. Older builds cannot edit version 3.

Changing [AutoPilot priority](gaming.md#autopilot-priority) to Efficiency or Responsive writes version 4 with all version 3 fields plus `priority` (1 or 2 respectively). Standard is 0 and is implied for all older formats. Return to Standard to save in the earliest compatible format. Use a matching build of the service. Priorities and decision history are excluded from game exports.

A damaged or oversized file disables editing until repaired or moved aside with the app closed. Inspection and unrecognized devices use temporary rules. Detection, AutoPilot, global hotkeys and Smart Cooling are session options and always start off.

AutoPilot evaluates both validated curves at each fan group's temperature and uses the higher requested duty when controlling Eco or Balanced. Neither curve is rewritten. There is no extra on-disk cooling mode.

To edit it:
1. Exit RimePilot (tray icon > Exit). The app would overwrite your edits on its next change.
2. Edit the file.
3. Start RimePilot again. Saved hardware settings take effect after you enable control.

Parsing is forgiving:
- Unknown keys and invalid values are ignored, and the default is used instead.
- Lines starting with `#`, `;` or `[` are comments.
- Keys written by pre-release builds are still understood.

With no settings file, a fresh control session reads the current state and may subscribe to button events. An interrupted session runs [Safe Recovery](safe-recovery.md) first. Use monitoring for a read-only launch.

## Example

```ini
[rimepilot]
fan_units=duty
cpu_fan=auto
gpu_fan=auto
cpu_pct=50
gpu_pct=50
coolboost=0
gpu_oc=1
turbo=0
turbo_button=1
balanced=1
balanced_curve=60:10,70:16,80:32,87:62,92:100
eco=0
eco_curve=65:7,75:16,85:35,90:100
eco_gpu_mhz=1000
overdrive=1
boot_animation=0
usb_charge=30
win_key=1
kb_timeout=120
kb_restore=1
kb_effect=0
kb_speed=4
kb_brightness=100
kb_direction=1
kb_color=#00AEC7
zone1=#0000FF
zone2=#0080FF
zone3=#8000FF
zone4=#00AEC7
```

## Keys

### Fans

| Key | Values | Default | Meaning |
|---|---|---|---|
| `fan_units` | `duty` | `duty` | Marks fan percentages as real duty cycles. Files without it are from versions that stored the firmware's own values; those are converted when read, so the fans sound the same. |
| `cpu_fan`, `gpu_fan` | `auto`, `max`, `custom` | `auto` | Fan mode of the CPU fan / the GPU fans (outside Turbo, Balanced and Eco). |
| `cpu_pct`, `gpu_pct` | 0–100 | 50 | Custom speed, real duty in %. |
| `coolboost` | 0, 1 | 0 | Acer's stronger Auto fan curve. |

### Performance

| Key | Values | Default | Meaning |
|---|---|---|---|
| `gpu_oc` | 0 Normal, 1 Faster, 2 Turbo | 0 | GPU overclock outside Turbo mode. Turbo is capped to Faster outside Turbo mode, because the firmware treats GPU level Turbo as Turbo mode. |
| `turbo` | 0, 1 | 0 | Turbo mode. Not restored on battery. |
| `turbo_button` | 0, 1 | 1 | Watch the physical Turbo button (tray menu > Watch Turbo button). |
| `balanced` | 0, 1 | 0 | Balanced mode. |
| `balanced_curve` | curve | see below | Balanced fan curve. |
| `eco` | 0, 1 | 0 | Eco mode. |
| `eco_curve` | curve | see below | Eco fan curve. |
| `eco_gpu_mhz` | 0, or 300–3000 | 1000 | GPU clock cap in Eco mode (`nvidia-smi -lgc`). 0 means no cap. |

At most one of `turbo`, `balanced` and `eco` should be 1. If several are, Turbo wins over Eco,
and Eco over Balanced.

### Display and system

These three are kept by the firmware itself. RimePilot reads them from the firmware at start,
so the values here are only a record of the last state.

| Key | Values | Default | Meaning |
|---|---|---|---|
| `overdrive` | 0, 1 | 1 | LCD overdrive. |
| `boot_animation` | 0, 1 | 1 | Boot animation and sound. |
| `usb_charge` | 0, 10, 20, 30 | 0 | USB charging when off: 0 = off, otherwise the battery level at which it stops. |

### Keyboard

| Key | Values | Default | Meaning |
|---|---|---|---|
| `win_key` | 0, 1 | 1 | 1 = Windows and Menu keys work, 0 = locked by the firmware. |
| `kb_timeout` | 0–255 seconds | 120 | Backlight off after this long without typing; 0 = never. The window offers 0, 30, 60 and 120. |
| `kb_restore` | 0, 1 | 1 | Restore the keyboard lighting below at start and after sleep. A first start writes 0, because the current effect can't be read; it becomes 1 when you change the lighting in the window. |
| `kb_effect` | 0 Static, 1 Breathing, 2 Neon, 3 Wave, 4 Shifting, 5 Zoom | 0 | Lighting effect. |
| `kb_speed` | 1–9 | 4 | Effect speed. |
| `kb_brightness` | 0–100 | 100 | Backlight brightness. The window uses steps of 25. |
| `kb_direction` | 1 right to left, 2 left to right | 1 | Direction for Wave and Zoom. |
| `kb_color` | `#RRGGBB` | `#00AEC7` | Color for Breathing, Neon and Zoom. |
| `zone1` … `zone4` | `#RRGGBB` | `#00AEC7` | Static color per zone (the PT515-51 has three). |

## Fan curves

A curve is a list of `temperature:duty` points, e.g. `60:10,70:16,80:32,87:62,92:100`.

- Below the first point's temperature, the fans are **off**.
- Between points, the duty rises linearly.
- From the last point on, the fans run at that point's duty.

A curve is accepted only if all of these hold. Otherwise the default is used, so a typo can never
leave the fans too slow:
- 1 to 8 points;
- temperatures between 40 and 95 °C, strictly rising;
- duties between 0 and 100, never falling;
- **the last point is 100 %**, so the fans always reach full speed by 95 °C at the latest.

Defaults:

| Mode | Curve |
|---|---|
| Balanced | `60:10,70:16,80:32,87:62,92:100` |
| Eco | `65:7,75:16,85:35,90:100` |

The CPU fan follows the CPU temperature and the GPU fans follow the GPU temperature, both with
the smoothing and hysteresis described in the
[user guide](user-guide.md#how-the-fan-curves-behave).

## Keys from pre-release builds

| Old key | Read as |
|---|---|
| `silent`, `silent_curve` | `balanced`, `balanced_curve` |
| `quiet`, `quiet_curve`, `quiet_gpu_mhz` | `eco`, `eco_curve`, `eco_gpu_mhz` |
| `lcd_overdrive` | `boot_animation`. Old versions wrote the boot animation setting under this name by mistake. |

They are written back under the new names at the next save.
