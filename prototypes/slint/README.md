# RimePilot · Native Windows desktop

RimePilot brings the performance selector, paired CPU and GPU instruments and interactive charts together on the native Windows dashboard. The desktop client links the repository’s Rust library with default features disabled. The WebView2 dashboard remains available through the original build. **Use --inspect for a read-only evaluation.** A normal launch can request a hardware session on a verified PT515-51.

![RimePilot native dashboard in Pearl with Windows readings](../../docs/images/slint-overview.png)

## Try it

From the repository root in PowerShell 7, with the Rust MSVC toolchain (1.95 or later), Windows SDK and Visual Studio C++ build tools installed, run

```powershell
.\prototypes\slint\build.ps1 -Test -Lint
.\target\slint\release\rimepilot-slint.exe --inspect
.\target\slint\release\rimepilot-slint.exe --inspect --skia --fa
```

The first build downloads dependencies and the Skia engine. This build uses the dynamic MSVC runtime and a separate target directory. The default renderer is FemtoVG with OpenGL. Use `--skia` for Direct3D. The explicit API selection makes an unsupported configuration fail instead of silently switching engines. The OpenGL renderer requires a working graphics driver. Its wave effect can fall back to CPU rendering independently.

On first normal launch, **Quick start** shows your model and the current monitoring status. Language, motion and the optional **Minimize to tray** switch take effect immediately. Open the dashboard, check compatibility, press Escape or click outside to finish. Reopen it from Settings. Inspection and benchmark launches skip automatic onboarding.

![Persian Quick start](../../docs/images/slint-start-fa.png)

- English is the initial language. Use the language button or start with `--fa` for Persian. The tray host remembers user changes to language, theme, motion, chart range and window behavior in `%APPDATA%\RustyPredator\slint-v2.bin`. Existing v1 preferences are read when no v2 file exists. Benchmark launches ignore saved settings and skip preference writes.
- **Smooth** is the default. Windows usage refreshes every second. Smooth animates the ribbon on entry and profile hover, chart motion, navigation and the fan illustration. **Standard** uses short transitions, while **Lite** turns motion off. Both use two-second Windows samples. Hardware sampling stays at two seconds. Use the header menu or launch with `--smooth`, `--standard` or `--light`.
- **Thermals** shows CPU and GPU temperature, RPM and duty when available. The system temperature and third fan appear when reported. An unavailable label or dash indicates a missing or invalid reading. If the vendor GPU temperature is unavailable, a Windows worker queries display adapters and shows the highest valid WDDM reading. The footer indicates the source. This is for display only. In Smooth, each rotor follows its own reported RPM at a deliberately slowed rate of one visual turn per 5,000 milliseconds at 1,000 RPM, capped at 8,000 RPM. A stopped or missing tachometer stops continuous motion. A short hover tilt still works. Use the numeric RPM for measurement.
- On a verified device with restricted WMI, select **Read sensors** and approve the read-only helper. This session cannot change settings. Select **End sensor access** to close it. **Enable control** is a separate action that can restore saved hardware settings after approval. Both actions are disabled in inspection mode.
- **End control** keeps monitoring open and releases the active RimePilot profile. Manual fan choices persist. If the previous session was interrupted, the first approved connection may be used for [Safe Recovery](../../docs/safe-recovery.md) alone.
- **Auto** hands both fan groups to firmware and exits the performance profile, retaining the manual GPU preference and saved custom percentages. **Eco**, **Balanced** and **Turbo** use the controller’s existing power and cooling rules. Turbo needs external power and sufficient charge. The heading reflects the confirmed state. Hovering previews the profile description without changing hardware.
- Hover either usage chart for a synchronized reading, then click to pin. Select **Temperature history** or a thermal card for combined curves. Switch between usage and temperature, select a one- or five-minute interval and click a legend item to isolate a series. Use the arrow keys for adjacent samples. Click the same sample, use × or press Escape with chart focus to release. The chart grows with the observed interval, keeps at most 301 samples per history and breaks curves across missing data.
- Drag the header, resize at the edges, or use the window buttons. **X** exits by default. Settings can send close and minimize to the tray independently. Tray **Exit** always quits. Use the tray button to hide and the tray icon to reopen. `--hidden` starts in the tray. Minimize pauses the sampler and keeps the window in memory. In monitoring mode with game tracking off, hiding to the tray exits the renderer and releases its resources. Restoring begins a new history. After a Windows resume notification the charts also start fresh. CPU load appears after two readings.
- The title bar’s info button opens **About**. The panel includes the Slint attribution widget. See [Slint licensing](https://slint.dev/licensing.html) and the [icon notices](ui/icons/LICENSE.txt). The project source retains its MIT license. **About → Font license** displays the bundled SIL Open Font License notices for [Ario](ui/fonts/Ario-OFL.txt) and [Chakra Petch](ui/fonts/OFL.txt). The build copies both notices next to the executable. Include them when distributing the build.

## Smooth interactions

**Ctrl+K** or the search icon opens the command palette from a full dashboard page. Type a page, function or keyword in English or Persian. Use ↑ and ↓ or Tab and Shift+Tab, Enter to open and Esc to dismiss. Try `FPS`, `فن` or `theme`. The shortcut is local to RimePilot. Commands open views, including the game monitor, without starting tracking or enabling device control.

**Overview → Analyze** opens a larger live plot. Change between Usage and Temperature, then scroll on the plot or select 12 s, 24 s, 1 m or 5 m. Zoom follows the newest reading. The temporary range leaves the dashboard preference unchanged. A floating readout follows the nearest recorded timestamp. Click to hold it and step with the arrow keys. Esc clears the pin before closing analysis. A pin expires as its sample leaves the visible range.

The two strips show the current value, minimum, 95th percentile and valid sample count for each channel. The legend shows mean and peak. Statistics use individual valid readings in the visible window, without interpolation or time weighting. P95 uses nearest rank, so it can equal the peak in short windows. Missing channels show a dash and contribute no samples.

![Live analysis with a pinned sample](../../docs/images/slint-analysis.png)

[Live analysis in Persian](../../docs/images/slint-analysis-fa.png)

![Persian command palette](../../docs/images/slint-commands-fa.png)

Smooth tracks the pointer directly on thermal, battery, chart and profile surfaces, navigation and common actions. Intensity fades separately. At launch the logo, cards and banner enter together. A slim accent sweeps across the title bar on a palette change. The rotor has a separate stationary light and moving blades. A brief click highlight follows the point of activation. Confirmation feedback follows a successful Studio apply or a device acknowledgement. Static dashboard surfaces are cached when eligible. A charging pulse runs on entry, when charging begins and on hover. Smooth keeps the display cadence during a chart glide and shortens the transition for small advances away from the pointer. These effects do not affect hardware.

The [OpenGL pass](src/ribbon_gl.rs) renders the [wave shader](src/ribbon.frag) into one window-local RGBA texture on desktop OpenGL 3.3 or newer. It draws only when the size, phase or color changes, up to 4096 × 1080 physical pixels. The same renderer callback handles optional timing measurements. Skia, unsupported contexts, shader setup failure and the diagnostic option `--cpu-wave` use the [CPU path](src/airflow.rs), capped at 3072 × 864. Changing a preview changes the shape and hue. Moving across a settled banner updates only the light. Standard uses centered highlights and shorter transitions. Lite disables these effects. The footer briefly reports confirmed profile or access changes and sensor fallback. It does not send system notifications.

In Smooth, the [stroke renderer](src/plot.rs) draws the CPU, RAM, thermal and cooling curves at the settled physical plot size. The reveal clip and pointer move independently of the stroke. Changing the data or resizing the chart refreshes the image. Standard and Lite retain the native path.

![Amber dashboard with the Analyze shortcut and antialiased ribbons](../../docs/images/slint-smooth.png)

With game detection active, a matched foreground window covering the whole dashboard suspends new chart paths and decorative fan and charging animation. History and HUD samples continue. Sensor labels catch up on return. A stable exact foreground game match also avoids repeated full process snapshots. A visible second display and Quick panel keep updating. See the [validation procedure](../../docs/performance-validation.md#phase-65-adaptive-rendering).

## Quick panel and window settings

Open **Quick panel** next to Customize, right-click the tray icon or launch with `--quick`. The panel opens on top. Click the pin to let other windows cover it for this renderer session. It follows the dashboard’s thermal card order, resource order and battery visibility. It shows CPU and GPU temperatures, two fan speeds, load, memory and battery. A Windows label identifies the GPU fallback. Missing readings show dashes. During an approved control session, available profiles replace the dashboard button. The same capability and power checks apply. Use the restore icon or Escape to expand. A direct panel launch skips the welcome screen for that launch only.

![Quick panel in Iris](../../docs/images/slint-quick.png) ![پنل سریع در تم روشن](../../docs/images/slint-quick-fa.png)

While the dashboard has focus, press **Ctrl + Shift + M** to switch views, **Ctrl + Shift + H** to park in the tray or **Ctrl + ,** for Settings. The panel shares the dashboard process and sampling history. Switching out of an editor can discard uncommitted fields. Save edits before switching views.

**Settings → Remember window** is on by default. Normal placement and maximization survive parking and relaunch. **Window size → Reset** centers the default dashboard on the current display. The panel always opens at the bottom right and never replaces your dashboard geometry.

**Settings → Start at sign-in** is optional and off by default. The current user's Windows Run entry starts this exact executable with `--hidden`. Disable it before moving the file. The option is unavailable during inspection, benchmarks and unmanaged launches, or if another installation owns the entry. Enabling it never requests a hardware session. Avoid enabling a second scheduled startup task.

Launching normally again asks the resident tray to show the dashboard. A second `--hidden` launch leaves it alone. The button launcher's `--toggle` opens or raises the window and parks it if already in front. Inspection and benchmarks always use isolated hosts. Windows can restrict focus changes.

## Native pages

- On PT515-51, **Cooling → Fan layout** opens a [read-only schematic](../../docs/device-support.md#fan-layout). The display preserves physical group orientation in both languages.
- **Cooling** shows fan groups and CoolBoost availability. In monitoring mode try the Balanced example locally. Drag the points or focus one and use the arrow keys. In a control session each supported group has Auto, Max and Custom with numeric duty input. Balanced and Eco curves require an explicit save. The last point stays at 100%. Selecting a fan group mode leaves the active performance profile.
- **Performance** offers supported profiles, GPU overclock, graphics switching and display overdrive. GPU mode changes take effect after a manual restart. In Balanced, Eco or Turbo, save a game name with the current profile for manual activation. These presets live in `slint-games.json` in the [model directory](../../docs/settings-file.md). For [automatic rules and keyboard shortcuts](../../docs/gaming.md), add a game executable, check Preview and opt into Auto-apply during a control session. Enable Smart Cooling under Cooling.
- [Gaming overlay](../../docs/gaming.md#gaming-overlay) offers optional frame telemetry, analysis and a click-through Win32 HUD. Starting tracking keeps the renderer resident and samples matched games while minimized or hidden.
- **Lighting** includes a schematic keyboard and a short replay in Smooth. Try the local four-zone preview, hue strip, color field, swatches and `#RRGGBB` input. During control, select a supported zone or effect color and use Apply color. Under Static, try [RGB Studio](../../docs/gaming.md#rgb-studio) to build a multi-zone palette.
- **System** shows the profile ID or family, battery health when Windows reports both capacities and a list of individual features. Use **Review report → Copy report** to share a local summary manually. Scroll down for Windows monitoring and firmware feature status, including backlight timeout, Windows key, boot sound, Turbo button and USB charging. The side panel shows model, BIOS and six sensor slots. A dash is a missing reading.
- **Settings** includes Amber, Iris, Jade, Coral, Sky and OLED. Pearl is the light default for fresh installs. Choose English or Persian, Smooth, Standard or Lite, history length and tray behavior. Reset returns the window to 1060 × 700 logical pixels.

[Cooling in Persian](../../docs/images/slint-cooling-fa.png) · [Performance in English](../../docs/images/slint-performance.png) · [Settings in Persian](../../docs/images/slint-settings-fa.png)

![Persian native dashboard in Amber](../../docs/images/slint-overview-fa.png)

### Hardware boundary

[View the English access guide](../../docs/images/slint-access.png) · [راهنمای فارسی فعال‌سازی کنترل](../../docs/images/slint-access-fa.png)

[The native bridge](src/hardware.rs) reuses the [read-only worker](../../src/inspection.rs), [utility scan](../../src/conflicts.rs) and [hardware broker](../../src/broker.rs). Inspection, benchmarking and an unmanaged dashboard cannot start control. A normal launch starts in monitoring mode. The exact verified model can request **Enable control**. Choose **Continue** after reviewing the in-app guide and closing competing utilities. Approve Windows with the same account. The dashboard shows approval and verification separately. Direct **Run as administrator** displays a bilingual guide and exits. The elevated helper checks the model and sensor layout again before restoring saved settings. Without ordinary WMI access, the helper can attempt the layout check only after approval. A detected layout mismatch blocks control.

Live hardware writes, sleep recovery, game workloads and the cost of a connected hidden session still require physical validation. The dashboard leaves the installed application, key mappings and scheduled tasks alone. On a PT515-51 the native tray can optionally handle the [physical button](../../docs/predatorsense-button.md) via Settings or with `--predator-key` at startup. Slint UI preferences and game presets are independent. Both builds use the same underlying firmware settings.

## Personalize the dashboard

Select **Overview → Customize** or **Settings → Dashboard layout**. Drag one resource card onto another to swap their positions. The arrow buttons also work with Tab and Enter. Set the first temperature card, hide the battery to widen the charts, or start with temperature history. When history is expanded, the two plotted series share a wide panel and a middle battery moves to the trailing edge. Order follows the reading direction.

![Layout editor showing three reorderable cards](../../docs/images/slint-layout.png)

Open **Settings → Theme Studio** to preview a base palette, edit either accent using swatches or six-digit hex values, and choose Segoe UI, Tahoma, Calibri or **Gaming**. **Compact** shortens the dashboard banner and spacing to give charts more height. The renderer adjusts custom color brightness on light and dark surfaces. Choosing a preset directly in Settings disables the accent overrides.

- **Gaming** is the initial type setting. Saved font selections take precedence. It uses [Chakra Petch](https://github.com/google/fonts/tree/main/ofl/chakrapetch) for English and large numbers and [Ario](https://github.com/MohamadDarvishi/Ario) for Persian titles. Persian instructions retain Segoe UI. Try `RP1-1-1-589DF4-FFB28A-3-0` for a dark gaming theme. The [winged R](ui/icons/Wing.svg) stays visible in the header and Windows tray. The [wordmark](ui/brand.slint) follows the palette independently of the selected typeface.
- **Gallery & Mica** keeps three local looks. Choose **Store current** to capture your draft, **Preview** to try a slot and **Replace** twice to overwrite. The optional [Windows Mica backdrop](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwm_systembackdrop_type) defaults to Solid. Windows controls the final effect. A rejected request leaves the canvas opaque.
- **Save changes** applies all three tabs. **Reset** resets the current layout or theme draft. **Cancel**, Escape or clicking outside discards the drafts and restores the previous background.
- **Copy code** copies one RP1 theme. To try it on another machine, paste it into the theme code field, choose **Import**, then save. For example, try `RP1-1-1-589DF4-EC71A1-0-0`. The code contains one look. Gallery, backdrop, card order, language, device settings and game rules stay local.
- The [layout editor](ui/layout.slint) and [theme sheet](ui/personalize.slint) use [validated preferences](src/studio.rs). They need no hardware approval. While covered, the dashboard skips periodic plot generation and retains the underlying history.
- The [vector mark](ui/icons/Wing.svg) supplies the title bar, About, tray and embedded MSVC application icon. [build.rs](build.rs) renders nine sizes from 16 to 256 pixels and also creates `RimePilot.ico` in Cargo's build output directory.

![Gaming type and linked chart hover in Iris](../../docs/images/slint-wing.png)

![Theme Studio with Persian interface](../../docs/images/slint-theme-fa.png)

![Local gallery in Iris](../../docs/images/slint-gallery.png)

## Native tray lifecycle

The executable has a tray role, a dashboard role and optional elevated roles for sensor access, hardware control or frame timing. The [Win32 tray](src/tray.rs) owns the icon and waits for Windows messages. The [host](src/host.rs) starts a Slint renderer on demand. A hidden launch skips the dashboard, graphics context and sampler. After an Explorer restart, the host re-registers the icon. If registration fails, the host shows the dashboard and disables hiding.

Inherited pipes carry one-byte window requests and two-byte [session flags](src/session.rs). A distinct exit status tells the host when the user hides the window. Host loss closes the dashboard input channel. Read-only parking discards samples and pins. The dashboard can restore saved placement on the next launch. While approval is pending or control is active, hiding pauses display sampling and keeps the dashboard process alive to retain the broker connection. Reopening continues the session. A lost connection clears control state and restores a hidden window. Exiting ends the session.

Run `./prototypes/slint/build.ps1 -Test -Lint -Desktop` for the full suite including the bilingual hover check and `test-tray.ps1` on an interactive Windows desktop with room for a 1060 × 700 logical window. The input test dispatches hover, drag and button events directly through Slint. The tray check tests hidden startup, Quick panel transitions, close to tray, preference transfer, a simulated Windows resume notification, rapid reopen and exit. [Window tests](test-window.ps1) use a disposable inspection profile. To keep the current executable in use, pass the same `-BuildFolder` name to the build and validation scripts for an independent output under `target`.

## Dashboard design

The default Pearl theme pairs a dark profile banner with a light workspace. The six dark themes use the same hierarchy. Navigation collapses to labeled-on-hover icons in narrow windows. The Persian layout mirrors the cards and navigation while keeping chronological plots left to right.

- [dashboard.slint](ui/dashboard.slint) handles layout, the mirrored Persian view, window controls and About.
- [workspace.slint](ui/workspace.slint) renders capability-aware rows from [pages.rs](src/pages.rs). [editors.slint](ui/editors.slint) contains the interactive curve and keyboard preview. [colors.slint](ui/colors.slint) owns the local picker. [gaming.slint](ui/gaming.slint) binds to the [session coordinator](src/hardware/automation.rs).
- [components.slint](ui/components.slint) defines the palette, typography and shared controls.
- [profiles.slint](ui/profiles.slint) draws the moving ribbons and profile controls. [instruments.slint](ui/instruments.slint) renders fan, battery and temperature readings from [thermal.rs](src/thermal.rs) and [metrics.rs](src/metrics.rs).
- [chart.slint](ui/chart.slint) renders the graph and inspection controls. [history.rs](src/history.rs) supplies the time scale, paths and sample selection. Monotone cubic segments preserve peaks and avoid overshoot.

## Performance validation

See the [current test matrix and results](../../docs/performance-validation.md) for individual motion settings, repeated dashboard cycles, power, gaming and resume. The [archived measurements](measurements-archive.md) cover phases 1.1 through 1.4.

### Repeat the comparison

Close other RimePilot instances first for a controlled comparison. The WebView2 pass requires this. Slint-only passes count only the new host and its descendants. Build both versions in release mode. Run the following in a normal desktop session with the same power plan, display scaling and background workload.

```powershell
cargo build --release --locked
.\prototypes\slint\build.ps1
.\prototypes\slint\compare.ps1 -Seconds 20 | ConvertTo-Json -Depth 5
```

[compare.ps1](compare.ps1) starts each dashboard separately, waits four seconds per state, samples about once a second, hides, restores and exits. The baseline uses `--inspect` and isolated settings under `target/compare`. Slint uses a test-only stdin listener with `--benchmark` that invokes tray actions and returns renderer PIDs on stdout. For a native-only run, use `-Renderer FemtoVG` for Smooth, add `-Standard` for shorter transitions or `-Light` for Lite. Do not interact with the windows during a run.

- Memory is the sum of private working sets for the app and its WebView2 descendants. It excludes shared pages, GPU allocations and external services. This differs from the total working set reported by [measure-usage.ps1](../../tools/measure-usage.ps1).
- CPU is process time divided by elapsed time and logical processor count. GPU is the busiest engine by mean running time across the selected processes, using Windows raw GPU performance counters. An absent counter is reported as null. Zero means no activity resolved at the sampling precision.
- Window timings end when a visible main window wider than 400 pixels is detected. They include polling delay and do not measure first paint or readiness of the data. The WebView2 dashboard may still be loading.
- The Slint renderers use the same UI. The older inspection screen includes more device information and checks. These measurements compare builds on one machine. They cannot isolate framework cost or predict gaming performance.
