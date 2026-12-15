# RimePilot · Native Windows desktop

RimePilot brings the performance selector, paired CPU and GPU instruments and interactive charts together on the native Windows dashboard. **Use --inspect for a read-only evaluation.** A normal launch can request a hardware session on a verified PT515-51.

![RimePilot native dashboard in Pearl with Windows readings](images/slint-overview.png)

## Try it

From the repository root in PowerShell 7, with the Rust MSVC toolchain (1.95 or later), Windows SDK and Visual Studio C++ build tools installed, run

```powershell
.\scripts\build.ps1 -Test -Lint
.\target\native\release\RimePilot.exe --inspect
.\target\native\release\RimePilot.exe --inspect --skia --fa
```

The first build downloads dependencies and the Skia engine. This build uses the dynamic MSVC runtime. The default renderer is FemtoVG with OpenGL. Use `--skia` for Direct3D. The explicit API selection makes an unsupported configuration fail instead of silently switching engines. The OpenGL renderer requires a working graphics driver. Its wave effect can fall back to CPU rendering independently.

On first normal launch, [setup](windows-service.md#first-run) shows your model, profile choices and startup options. **Settings → Quick start** shows your model and the current monitoring status. Language, motion and the optional **Minimize to tray** switch take effect immediately. Open the dashboard, check compatibility, press Escape or click outside to finish. Reopen it from Settings. Inspection and benchmark launches skip automatic onboarding.

![Persian Quick start](images/slint-start-fa.png)

- English is the initial language. Use the language button or start with `--fa` for Persian. The tray host remembers user changes to language, theme, motion, chart range and window behavior in `%APPDATA%\RimePilot\slint-v2.bin`. Existing v1 preferences are read when no v2 file exists. Benchmark launches ignore saved settings and skip preference writes.
- **Smooth** is the default. Windows usage refreshes every second. Smooth animates the ribbon on entry and profile hover, chart motion, navigation and the fan illustration. **Standard** uses short transitions, while **Lite** turns motion off. Both use two-second Windows samples. Hardware sampling stays at two seconds. Use the header menu or launch with `--smooth`, `--standard` or `--light`.
- **Thermals** shows CPU and GPU temperature, RPM and duty when available. The system temperature and third fan appear when reported. An unavailable label or dash indicates a missing or invalid reading. If the vendor GPU temperature is unavailable, a Windows worker queries display adapters and shows the highest valid WDDM reading. The footer indicates the source. This is for display only. In Smooth, each rotor follows its own reported RPM at a deliberately slowed rate of one visual turn per 5,000 milliseconds at 1,000 RPM, capped at 8,000 RPM. The dashboard and cooling map integrate a 320 ms change of speed without resetting the angle. A stopped or missing tachometer freezes the rotor immediately. Hover moves the reflection. Use the numeric RPM for measurement.
- On a verified device with restricted WMI, select **Read sensors** and approve the read-only helper. This session cannot change settings. Select **End sensor access** to close it. **Enable full control** is a separate action that can restore saved hardware settings after approval. Both actions are disabled in inspection mode.
- **End control** keeps monitoring open and releases the active RimePilot profile. Manual fan choices persist. If the previous session was interrupted, the first approved connection may be used for [Safe Recovery](safe-recovery.md) alone.
- **Vitals** replaces **Thermals** when only Windows telemetry is available. If CPU temperature is missing, the CPU card shows load with a percent sign and marks the temperature as missing. Select it for usage history. A measured temperature opens thermal history. On monitoring-only laptops the banner offers **Device**, **Analysis** and **Battery Care**. The sidebar on every workspace can show Windows readings when vendor readings are absent.
- **Default** hands both fan groups to firmware and exits the performance profile, retaining the manual GPU preference and saved custom percentages. **Eco**, **Balanced** and **Turbo** use the controller’s existing power and cooling rules. Turbo needs external power and sufficient charge. The heading reflects the confirmed state. Hovering previews the profile description without changing hardware.
- Hover either usage chart for a synchronized reading, then click to pin. Select **Temperature history** or a thermal card for combined curves. Switch between usage and temperature, select a one- or five-minute interval and click a legend item to isolate a series. Use the arrow keys for adjacent samples. Click the same sample, use × or press Escape with chart focus to release. The chart grows with the observed interval, keeps at most 301 samples per history and breaks curves across missing data.
- Drag the header, resize at the edges, or use the window buttons. **X** exits by default. Settings can send close and minimize to the tray independently. Tray **Exit** always quits. Use the tray button to hide and the tray icon to reopen. `--hidden` starts in the tray. Minimize pauses the sampler and keeps the window in memory. In monitoring mode with game tracking off, hiding to the tray exits the renderer and releases its resources. Restoring begins a new history. After a Windows resume notification the charts also start fresh. CPU load appears after two readings.
- The title bar’s info button opens **About**. The panel includes the Slint attribution widget. See [Slint licensing](https://slint.dev/licensing.html) and the [icon notices](../assets/icons/LICENSE.txt). The project source retains its MIT license. **About → Font license** displays the bundled SIL Open Font License notices for [Ario](../assets/fonts/Ario-OFL.txt) and [Chakra Petch](../assets/fonts/OFL.txt). The build copies both notices next to the executable. Include them when distributing the build.

## Smooth interactions

The light follows the pointer at full resolution. A fixed rectangular clip bounds the glow and opposing shadow before the rounded card mask is applied. This keeps the mask's render target the same size as the pointer travels. The performance banner shares its rounded mask with the glow. Its image binding tracks the current wave sample so the phase can keep moving after the color transition finishes.

**Ctrl+K** or the search icon opens the command palette from a full dashboard page. Type a page, function or keyword in English or Persian. Use ↑ and ↓ or Tab and Shift+Tab, Enter to open and Esc to dismiss. Try `FPS`, `فن` or `theme`. The shortcut is local to RimePilot. Commands open views, including the game monitor, without starting tracking or enabling device control.

**Overview → Analyze** opens a larger live plot. Change between Usage and Temperature, then scroll on the plot or select 12 s, 24 s, 1 m or 5 m. Zoom follows the newest reading. The temporary range leaves the dashboard preference unchanged. A floating readout follows the nearest recorded timestamp. Click to hold it and step with the arrow keys. Esc clears the pin before closing analysis. A pin expires as its sample leaves the visible range.

The two strips show the current value, minimum, 95th percentile and valid sample count for each channel. The legend shows mean and peak. Statistics use individual valid readings in the visible window, without interpolation or time weighting. P95 uses nearest rank, so it can equal the peak in short windows. Missing channels show a dash and contribute no samples.

![Live analysis with a pinned sample](images/slint-analysis.png)

[Live analysis in Persian](images/slint-analysis-fa.png)

![Persian command palette](images/slint-commands-fa.png)

Smooth tracks the pointer directly on thermal, battery, chart and profile surfaces, navigation and common actions. Intensity fades separately. At launch the logo, cards and banner enter together. A slim accent sweeps across the title bar on a palette change. Smooth shares a 384 × 384 impeller texture across the dashboard and fan map. A [build step](../crates/app/impeller.rs) shades a swept 23-vane surface using normals and supersampling. Reflections stay in the housing while the texture rotates. This is a stylized illustration. The blade count and chassis art do not identify physical parts. A brief click highlight follows the point of activation. Confirmation feedback follows a successful Studio apply or a device acknowledgement. Static dashboard surfaces are cached when eligible. A 1.45-second charging pulse runs on entry, when charging begins and when the pointer enters the card. Holding the pointer still leaves the dial at rest. The battery gauge distinguishes external power from active charging and shows a check at 100% on AC when Windows no longer reports charging. Smooth keeps the display cadence during a chart glide and shortens the transition for small advances away from the pointer. These effects do not affect hardware.

The [OpenGL pass](../crates/app/src/ribbon_gl.rs) renders the [wave shader](../crates/app/src/ribbon.frag) into one window-local RGBA texture on desktop OpenGL 3.3 or newer. It draws only when the size, phase or color changes, up to 4096 × 1080 physical pixels. The same renderer callback handles optional timing measurements. Skia, unsupported contexts, shader setup failure and the diagnostic option `--cpu-wave` use the [CPU path](../crates/app/src/airflow.rs), capped at 3072 × 864. Changing a preview changes the shape and hue. Moving across a settled banner updates only the light. Standard uses centered highlights and shorter transitions. Lite disables these effects. The footer briefly reports confirmed profile or access changes and sensor fallback. It does not send system notifications.

In Smooth, the [stroke renderer](../crates/app/src/plot.rs) draws the CPU, RAM, thermal and cooling curves at the settled physical plot size. The reveal clip and pointer move independently of the stroke. Changing the data or resizing the chart refreshes the image. Usage and temperature charts draw the area gradient into the same buffer as the stroke. Both charts share a sample time. The pointer lookup compares adjacent timestamps by binary search and a pin remains attached to its original sample until it leaves the time window. Standard and Lite retain the native path.

![Amber dashboard with the Analyze shortcut and antialiased ribbons](images/slint-smooth.png)

With game detection active, a matched foreground window covering the whole dashboard suspends new chart paths and decorative fan and charging animation. History and HUD samples continue. Sensor labels catch up on return. A stable exact foreground game match also avoids repeated full process snapshots. A visible second display and Quick panel keep updating. See the [validation procedure](performance-validation.md#phase-65-adaptive-rendering).

### Fan rendering

In Smooth, [Rotor](../ui/components/rotor.slint) rotates a single shared image on the FemtoVG GPU path. The [build step](../crates/app/impeller.rs) supersamples the curved blades, leading edge and occlusion once. Each visible fan integrates RPM changes over 320 ms at a slowed visual speed. The fixed housing, duty ring and sensor text can be reused while the blades turn. A pointer changes the housing reflection on both axes without moving the blade texture's center.

With zero or missing RPM, or while covered, the rotor stops reading the animation clock. Standard and Lite use static artwork. The [fan benchmark](performance-validation.md#phase-1010-fan-rendering) changes only the rendered RPM and duty. It never feeds the controller.

### Access status

The banner shows **Read only**, **Sensors active**, **Awaiting approval**, **Verifying device**, **Control active** or **Fan fallback**. Hover over the indicator for context. **Control active** requires confirmation from the hardware helper. **Fan fallback** means the helper is waiting for stable readings with the fans on Auto. Hiding the dashboard keeps an active session connected. **End control** and tray **Exit** end the session. See [Safe Recovery](safe-recovery.md) for what happens to each profile.

## Tray menu

Right-click RimePilot near the clock. During active control the menu shows a snapshot of CPU, GPU and system temperatures and the three fan speeds. A dash means no valid reading. The menu reuses recent dashboard data. With the dashboard parked it requests one reading when opened. While the read is pending, the rows display ellipses and the shortcuts are disabled. The open menu updates once when the response arrives. Reopen to refresh.

When the dashboard has unloaded, choose **Default**, **Eco** or **Balanced** directly in the menu. This changes and saves the active profile. Smart Profiles, pending edits and fan fallback can suppress these shortcuts. Use the dashboard or Quick panel for Turbo. The menu works in both languages and has no periodic refresh.

## Quick panel and window settings

Open **Quick panel** next to Customize, right-click the tray icon or launch with `--quick`. The panel opens on top. Click the pin to let other windows cover it for this renderer session. It follows the dashboard’s thermal card order, resource order and battery visibility. It shows CPU and GPU temperatures, two fan speeds, load, memory and battery. A Windows label identifies the GPU fallback. Missing readings show dashes. During an approved control session, available profiles replace the dashboard button. The same capability and power checks apply. Use the restore icon or Escape to expand. A direct panel launch skips the welcome screen for that launch only.

![Quick panel in Iris](images/slint-quick.png) ![پنل سریع در تم روشن](images/slint-quick-fa.png)

While the dashboard has focus, press **Ctrl + Shift + M** to switch views, **Ctrl + Shift + H** to park in the tray or **Ctrl + ,** for Settings. The panel shares the dashboard process and sampling history. Switching out of an editor can discard uncommitted fields. Save edits before switching views.

**Settings → Remember window** is on by default. Normal placement and maximization survive parking and relaunch. **Window size → Reset** centers the default dashboard on the current display. The panel always opens at the bottom right and never replaces your dashboard geometry.

**Settings → Start at sign-in** is optional and off by default. The current user's Windows Run entry starts this exact executable with `--hidden`. Disable it before moving the file. The option is unavailable during inspection, benchmarks and unmanaged launches, or if another installation owns the entry. The switch alone requests no hardware session. [Control access](windows-service.md#at-windows-sign-in) offers separate opt-in automatic modes. Avoid enabling a second scheduled startup task.

Launching normally again asks the resident tray to show the dashboard. A second `--hidden` launch leaves it alone. The button launcher's `--toggle` opens or raises the window and parks it if already in front. Inspection and benchmarks always use isolated hosts. Windows can restrict focus changes.

## Native pages

- On PT515-51, **Cooling → Fan layout** opens a [read-only schematic](device-support.md#fan-layout). The display preserves physical group orientation in both languages.
- **Cooling** shows fan groups and CoolBoost availability. In monitoring mode try the Balanced example locally. Drag the points or focus one and use the arrow keys. In a control session each supported group has Auto, Max and Custom with numeric duty input. Balanced and Eco curves require an explicit save. The last point stays at 100%. Selecting a fan group mode leaves the active performance profile.
- **Performance** offers AutoPilot rules, GPU overclock, graphics switching and display overdrive. GPU mode changes take effect after a manual restart. In Balanced, Eco or Turbo, save a game name with the current profile for manual activation. These presets live in `slint-games.json` in the [model directory](settings-file.md). For [automatic rules and keyboard shortcuts](gaming.md), try **Preview** and opt into **AutoPilot** from Overview during a control session. Game matching is optional. Enable Smart Cooling under Cooling.
- [Smart Profiles 2.0](gaming.md#smart-profiles-20) supports adaptive power outside games and an optional thermal guard for adaptive power and Balanced game rules. Search for AutoPilot with Ctrl+K. Decisions use the existing controller loop even with the window hidden.
- [Gaming overlay](gaming.md#gaming-overlay) offers optional frame telemetry, analysis and a click-through Win32 HUD. Starting tracking keeps the renderer resident and samples matched games while minimized or hidden.
- **Lighting** includes a schematic keyboard and a short replay in Smooth. Try the local four-zone preview, hue strip, color field, swatches and `#RRGGBB` input. During control, select a supported zone or effect color and use Apply color. Under Static, try [RGB Studio](gaming.md#rgb-studio) to build a multi-zone palette.
- **System** opens [Device compatibility](device-support.md#device-compatibility). **Status** shows the model match, active access and charge policy. **Hardware** lists individual feature checks. **Controls** groups Acer settings for backlight timeout, Windows key, boot sound, Turbo button and USB charging. The side panel shows model, BIOS and sensor readings. When vendor data is missing it shows Windows metrics instead. A dash means no reading. Use **Review report → Copy report** to share a local summary manually.
- [Smart Battery Care](battery-care.md) opens from the Overview card, System or the command palette. Compare capacities, inspect hourly charge and daily health, and optionally set a reminder that works in the tray.
- **Settings** includes Amber, Iris, Jade, Coral, Sky and OLED. Pearl is the light default for fresh installs. Choose English or Persian, Smooth, Standard or Lite, history length and tray behavior. Reset returns the window to 1060 × 700 logical pixels.

[Cooling in Persian](images/slint-cooling-fa.png) · [Performance in English](images/slint-performance.png) · [Settings in Persian](images/slint-settings-fa.png)

![Persian native dashboard in Amber](images/slint-overview-fa.png)

### Hardware boundary

Open **Settings → Control access** to check the [Windows service](windows-service.md) and configure sign-in. Ordinary launches start in monitoring. Full setup uses the service on the verified model. The portable package requests a separate Windows approval per control session. The [native bridge](../crates/app/src/hardware.rs) keeps read-only sensors separate. Inspection, benchmarks and unmanaged windows cannot start control.

Choose **Enable full control**, close competing utilities and review the confirmation before choosing **Start control**. The controller checks the model and sensor layout before restoring saved settings. A detected mismatch blocks control. Direct **Run as administrator** displays a bilingual guide and exits.

Live hardware writes, sleep recovery, game workloads and the cost of a connected hidden session still require physical validation. The dashboard leaves the installed application, key mappings and scheduled tasks alone. On a PT515-51 the native tray can optionally handle the [physical button](predatorsense-button.md) via Settings or with `--predator-key` at startup. Slint UI preferences and game presets are independent.

## Personalize the dashboard

Select **Overview → Customize** or **Settings → Dashboard layout**. Drag one resource card onto another to swap their positions. The arrow buttons also work with Tab and Enter. Set the first temperature card, hide the battery to widen the charts, or start with temperature history. When history is expanded, the two plotted series share a wide panel and a middle battery moves to the trailing edge. Order follows the reading direction.

![Layout editor showing three reorderable cards](images/slint-layout.png)

Open **Settings → Theme Studio** to preview a base palette, edit either accent using swatches or six-digit hex values, and choose Segoe UI, Tahoma, Calibri or **Gaming**. **Compact** shortens the dashboard banner and spacing to give charts more height. The renderer adjusts custom color brightness on light and dark surfaces. Choosing a preset directly in Settings disables the accent overrides.

- **Gaming** is the initial type setting. Saved font selections take precedence. It uses [Chakra Petch](https://github.com/google/fonts/tree/main/ofl/chakrapetch) for English and large numbers and [Ario](https://github.com/MohamadDarvishi/Ario) for Persian titles. Persian instructions retain Segoe UI. Try `RP1-1-1-589DF4-FFB28A-3-0` for a dark gaming theme. The [winged R](../assets/icons/Wing.svg) stays visible in the header and Windows tray. The [wordmark](../ui/components/brand.slint) follows the palette independently of the selected typeface.
- **Gallery & Mica** keeps three local looks. Choose **Store current** to capture your draft, **Preview** to try a slot and **Replace** twice to overwrite. The optional [Windows Mica backdrop](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type) defaults to Solid. Windows controls the final effect. A rejected request leaves the canvas opaque.
- **Save changes** applies all three tabs. **Reset** resets the current layout or theme draft. **Cancel**, Escape or clicking outside discards the drafts and restores the previous background.
- **Copy code** copies one RP1 theme. To try it on another machine, paste it into the theme code field, choose **Import**, then save. For example, try `RP1-1-1-589DF4-EC71A1-0-0`. The code contains one look. Gallery, backdrop, card order, language, device settings and game rules stay local.
- The [layout editor](../ui/pages/layout.slint) and [theme sheet](../ui/pages/personalize.slint) use [validated preferences](../crates/app/src/studio.rs). They need no hardware approval. While covered, the dashboard skips periodic plot generation and retains the underlying history.
- The [vector mark](../assets/icons/Wing.svg) supplies the title bar, About, tray and embedded MSVC application icon. [build.rs](../crates/app/build.rs) renders nine sizes from 16 to 256 pixels and also creates `RimePilot.ico` in Cargo's build output directory.

![Gaming type and linked chart hover in Iris](images/slint-wing.png)

![Theme Studio with Persian interface](images/slint-theme-fa.png)

![Local gallery in Iris](images/slint-gallery.png)

## Native tray lifecycle

The executable has a tray role, a dashboard role and optional elevated roles for sensor access, hardware control or frame timing. The [Win32 tray](../crates/app/src/tray.rs) owns the icon and waits for Windows messages. The [host](../crates/app/src/host.rs) starts a Slint renderer on demand. A hidden launch skips the dashboard, graphics context and sampler. After an Explorer restart, the host re-registers the icon. If registration fails, the host shows the dashboard and disables hiding.

Use **Hide to tray** or **Ctrl + Shift + H** to release the Slint dashboard while keeping an approved session active. Hover over the tray icon or open its menu to see the confirmed profile or fan fallback. Reopen the dashboard or Quick panel to see current readings. **Exit** ends the session. Ordinary minimize keeps the window in memory unless **Minimize to tray** is enabled.

AutoPilot and registered shortcuts continue in the host. Preview pauses until the window returns. Game tracking keeps its renderer loaded for the overlay and statistics. Approval, open control dialogs and pending operations can also keep the window loaded. Finish edits before hiding. Read-only sensor access ends when its renderer exits.

Active control keeps up to five minutes of recent chart samples in memory, with no background chart polling. Gaps over four seconds remain disconnected. Chart pins are cleared. Monitoring-only parking and Windows resume start fresh histories. A lost control connection while parked triggers a tray notification subject to Windows notification settings. Reopen the dashboard to review the error. See the [control lifecycle](developer-guide.md#control-ownership).

Run `./scripts/build.ps1 -Test -Lint -Desktop` for the full suite including the bilingual hover check and `test-tray.ps1` on an interactive Windows desktop with room for a 1060 × 700 logical window. The input test dispatches hover, drag and button events directly through Slint. The tray check tests hidden startup, Quick panel transitions, close to tray, preference transfer, a simulated Windows resume notification, rapid reopen and exit. [Window tests](../scripts/test-window.ps1) use a disposable inspection profile. To keep the current executable in use, pass the same `-BuildFolder` name to the build and validation scripts for an independent output under `target`.

## Dashboard design

The default Pearl theme pairs a dark profile banner with a light workspace. The six dark themes use the same hierarchy. Navigation collapses to labeled-on-hover icons in narrow windows. The Persian layout mirrors the cards and navigation while keeping chronological plots left to right.

- [dashboard.slint](../ui/dashboard.slint) handles layout, the mirrored Persian view, window controls and About.
- [workspace.slint](../ui/pages/workspace.slint) renders capability-aware rows from [pages.rs](../crates/app/src/pages.rs). [editors.slint](../ui/components/editors.slint) contains the interactive curve and keyboard preview. [colors.slint](../ui/pages/colors.slint) owns the local picker. [gaming.slint](../ui/pages/gaming.slint) binds to the [session coordinator](../crates/app/src/hardware/automation.rs).
- [components.slint](../ui/components/components.slint) defines the palette, typography and shared controls.
- [profiles.slint](../ui/pages/profiles.slint) draws the moving ribbons and profile controls. [instruments.slint](../ui/components/instruments.slint) renders fan, battery and temperature readings from [thermal.rs](../crates/app/src/thermal.rs) and [metrics.rs](../crates/monitoring/src/lib.rs).
- [chart.slint](../ui/components/chart.slint) renders the graph and inspection controls. [history.rs](../crates/app/src/history.rs) supplies the time scale, paths and sample selection. Monotone cubic segments preserve peaks and avoid overshoot.

## Performance validation

See the [current test matrix and results](performance-validation.md) for individual motion settings, repeated dashboard cycles, power, gaming and resume.
