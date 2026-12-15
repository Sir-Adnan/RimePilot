# RimePilot

## 0.3.5 · 2026-12-15

[Release notes](docs/releases/v0.3.5.md) · [AutoPilot guide](docs/gaming.md) · [Performance checks](docs/performance-validation.md)

- Choose a base profile and enable AutoPilot separately. Preview game and power decisions before applying them.
- See the confirmed profile, cooling cause and separate CPU and GPU readings in Live View. Smooth reuses the stationary fan lighting as blades rotate.
- Review CPU load by time, graphics activity, discharge trends and recent decisions in Performance.
- Use separate opt-ins for brightness, refresh rate and keyboard timeout on eligible devices.
- Keep both sensor histories through automatic Eco and Balanced transitions. Independent cooling responds to a rise on either sensor.
- Reduce work on covered dashboards and in the tray. Reuse timestamps and adapt passive chart motion to the distance travelled.

## 0.3.4 · 2026-12-15

[Release notes](docs/releases/v0.3.4.md) · [Upgrade guide](docs/installation.md) · [Control access](docs/windows-service.md)

- Recognize 39 Acer and ASUS models. Filter hardware checks by result and get guidance for access, driver and sensor issues.
- The redesigned installer explains each optional component and blocks side-by-side builds of the same version. The service checks its registered configuration and process identity before accepting a controller.
- Automated benchmark sessions skip notification icon registration to avoid leaving a taskbar entry for each build directory.
- Full setup installs an on-demand service and a desktop shortcut by default. English and Persian setup options lead into a new first-run profile and startup selector.
- Keep an active control session in the tray while releasing the dashboard. Reopen to reconnect and resume recent charts.
- Right-click for on-demand temperatures, fan speeds and three preset shortcuts while parked. Changing presets after automatic startup preserves saved keyboard lighting.
- Choose Last on AC to recall a stock Eco or Balanced profile when plugged in. Opt in to Auto control at sign-in on AC or on both power sources. The portable ZIP offers interactive control with a separate administrator prompt.
- The new MSI installs in Program Files. Remove older per-user builds first. Verified gaming controls remain limited to the PT515-51.

## 0.3.3 · 2026-12-15

[Release notes](docs/releases/v0.3.3.md) · [Compatibility](docs/device-support.md) · [Upgrade guide](docs/installation.md)

### Added

- Smart Battery Care with energy history, estimated health, charge reminders and separate firmware checks on eligible Acer laptops.
- Smart Profiles 2.0 with game, battery and temperature rules. Preview works independently of hardware control.
- A bilingual compatibility panel, a filtered local report and 25 exact model profiles across Acer and ASUS.
- Chart comparisons, a frame-time strip for the detailed gaming overlay, placement preview and three dashboard layouts.

### Changed

- Refined Smooth motion, fan shading, keyboard previews, battery indicators and Theme Studio. Shared chart textures reduce work during pointer movement.
- Added repeatable motion comparisons and a read-only sensor check for the PT515-51.

### Fixed

- Verify all three fan modes during profile changes and recovery. Confirm Turbo state before reporting success.
- Distinguish missing telemetry from zero and show Windows readings when vendor data is unavailable.

## 0.3.2 · 2026-12-14

- Consolidated the Windows application into one six-package Rust workspace. The root build now runs the same Slint desktop as the MSI and portable ZIP.
- Removed the browser client, demo, duplicate build paths and obsolete task installers. Restored `--identify` and `--status [FILE]` in the native executable.
- New preferences live in the RimePilot folder. Existing native preferences and game rules import once. Only an approved controller imports hardware profiles. Original settings remain available.
- Updated the build checks, documentation and release pipeline.

## 0.3.1 · 2026-12-14

- Shipped the native Windows dashboard as a per-user MSI and portable x64 ZIP. Both packages include licensing notices and version information.
- Added manual stable release checks and SHA-256 verified MSI downloads in Settings. Install explicitly after exiting the tray.
- Added a persistent PredatorSense key switch for Acer PT515-51 and an optional reversible cold-launch remap.
- Packages are unsigned. Live firmware, physical key, game, sleep and battery tests remain pending.

- Added local bilingual command search with Ctrl+K and a larger live chart with scroll zoom, floating sample details, minima, P95 and sample counts.
- Linked each Smooth rotor to its own reported speed, added a moving reflection, click feedback and confirmation receipts.
- Cached settled dashboard surfaces at display scale and adjusted chart transition time to the distance traveled. A fully covering game defers sensor labels. A confirmed game in the foreground avoids redundant process snapshots.

- Moved the native ribbon animation to an on-demand OpenGL pass with a CPU fallback. The motion test can verify the active path and compare both on the same display.
- Refined pointer highlights, layered rotor lighting, startup and palette transitions. Added display-resolution chart strokes, a curve guide, a game rule counter and bilingual theme samples.

- Fixed the native minimize button and tested restore from normal and maximized windows.
- Reworked Smooth with pointer-following light and shadow, antialiased ribbons and animated in-app profile feedback. Quick panel follows dashboard preferences and has a pin toggle.
- Reduced rendering behind matched game windows and skipped text formatting for hidden HUDs. Added a pointer timing test and simulated game coverage measurements.
- Added optional PT515-51 button support in the native tray with `--predator-key`.

- Added the bilingual [Quick panel](docs/native.md#quick-panel-and-window-settings), dashboard placement restore, optional sign-in to tray and single-instance launch routing.
- Shared live fan duty geometry, skipped hidden plots in panel mode and added repeatable rendering and window tests.

- Added bilingual Quick start, optional Windows Mica, three local theme slots and a [PT515-51 cooling diagram](docs/device-support.md#fan-layout).
- Reduced dashboard redraw work, merged flat chart segments while preserving samples and added a [Smooth rendering check](scripts/test-motion.ps1).

- Added the winged R, vector wordmark, Gaming typography with embedded Ario and Chakra Petch fonts, and motion-aware highlights on native cards, tabs and controls. Existing type selections are preserved.

- Updated Slint navigation, paired thermal cards, motion and brand mark with a nine-size embedded Windows icon.
- [Dashboard customization and Theme Studio](docs/native.md#personalize-the-dashboard) add card swaps, battery visibility, a starting chart view, two editable accents, fonts, density and portable theme codes.
- The renderer continues sampling while the dashboard is covered and catches up on the chart when the dialog closes.

- Native [gaming overlay](docs/gaming.md#gaming-overlay) with two sizes, four corners, optional frame capture, foreground session analysis and a 60-sample CSV export.
- RGB Studio adds four static palettes, gradients, reverse and fill tools. A single validated request applies supported zones with best-effort rollback.

- Slint [game detection](docs/gaming.md) with local rules, Preview, temporary power-aware Eco and Balanced profiles, manual override, JSON exchange and optional global shortcuts.
- Smart Cooling follows rapid temperature rises on the existing curves. Switching between curves preserves sensor fallback.
- Updated chart motion and profile artwork, a plug indicator with Windows charging status and a bilingual keyboard color picker with live preview, swatches and hex entry.

- Slint explains normal startup and administrator approval in English and Persian. Control, sensor access, release and graphics switching use in-app confirmation. The broker checks for a connected client after verification and bounds reply waits.
- Eight exact [model IDs](docs/device-support.md), model-scoped [settings migration](docs/settings-file.md), read-only ASUS inventory and a native compatibility report. PT515-51 remains the only control profile.
- Slint System shows per-feature status and aggregate battery health when both capacities are available.

- [Safe Recovery](docs/safe-recovery.md) records outstanding work before profile changes and checks every fan slot on handoff. Pending recovery gets its own approved connection. Slint adds **End control** and bilingual outcomes.
- The broker rechecks capabilities on resume and rebuilds curve targets from fresh samples. Curves require two good readings after a sensor outage. Unknown AC status blocks overclocking.
- Active Turbo set by the app is released on exit. Manual fan modes persist. Eco records its power plan before activation and tracks its own GPU cap.

- Slint starts a fresh CPU interval and clears stale temperatures and chart pins on resume.
- [Native validation](docs/performance-validation.md) now measures open, minimized and tray usage, private memory trends and repeated renderer lifetimes. Separate scenarios cover a running game, battery and manual sleep.
- [Native Slint preview](docs/native.md) with six bilingual pages, interactive fan curves, keyboard preview, seven palettes and optional close or minimize to tray. The original build still uses WebView2.
- Slint reuses Rust device detection, read-only monitoring, utility checks and the separate hardware helper. Hiding to the tray unloads the renderer in monitoring mode and ends sensor-only access. Pending approval and active control keep the client resident.
- The native dashboard now shows both fan groups, CPU and GPU temperatures, interactive load charts and a combined temperature history. Read sensors requests a dedicated read-only session on a verified laptop when standard access fails.
- Auto returns both fan groups to firmware in a single controller update. The native overview also exposes Eco, Balanced and Turbo, subject to capability and power checks.
- Smooth is the default. Standard shortens transitions and Lite disables motion. The tray remembers language, motion, palette, window behavior and chart range across launches.
- Standard-user CPU, RAM and power monitoring, with optional validated read-only Acer telemetry.
- Interactive graphs, battery gauge and detailed feature detection in English and Persian.
- Integrated window controls on recent WebView2 runtimes, tray preferences, resize and restore.
- Local checks for competing software and a resource measurement script.

## 0.3.0-alpha.1

- Normal user dashboard and startup tasks, UAC on demand for the separate hardware session.
- Family detection across laptop brands, capability matrix and local report with BIOS version.
- English by default with saved language preference.

- Persian and English dashboard, six themes, custom accents, motion settings and compact tray panel.
- Interactive fan curves, local temperature history, named game presets and lighting preview.
- Exact device matching, hardware-read-only inspection and a separate Acer command adapter.
- Existing Rusty Predator settings and single-instance identity are retained.

# Upstream Rusty Predator changelog

## 0.2.3 (2026-11-07)

- **Security:** the start-at-logon and PredatorSense button setups now copy the program to
  `C:\Program Files\Rusty Predator` and run that copy. Before, their tasks ran the program as
  administrator from wherever it was unzipped, where other programs could replace it. Run the
  install scripts again to move existing setups over.
- **Security:** the settings file, `debug.log` and Eco's saved power plan in
  `%APPDATA%\RustyPredator` are now written with the user's own rights, without administrator
  rights. Any program running as the user can redirect that folder, and the button task starts the
  app as administrator without a prompt, so such a program could have had it overwrite system
  files.
- **Security:** `shutdown.exe` and `nvidia-smi.exe` are now found from the Windows folder that
  Windows reports, not from the `%SystemRoot%` variable. Any program of the user can set that
  variable for the button task, which starts the app as administrator without a prompt, so such a
  program could have had the app run its own program as administrator.
- **Fixed:** signing out or shutting down now puts the fans back on Auto and removes Eco's limits,
  as Exit does. Before, Balanced or Eco could leave the fans off with no app to start them.
- **Fixed:** a Turbo button press made while the app was starting, or while its event connection
  was being re-established, was missed until the next press.
- **Removed:** the `turbo_button_events` and `turbo_rearm_probe` research tools, whose results
  are in the firmware notes.

## 0.2.2 (2026-11-06)

- **Changed:** the Turbo button is now reported by the firmware instead of checked once a second.
  The app switches on the firmware's Launch Manager mode at start and after sleep, and off at exit.
  It falls back to checking once a second if the firmware refuses the mode.

## 0.2.1 (2026-11-04)

- **Fixed:** after charging from below 40 % on AC, Turbo and GPU overclock levels stayed refused
  with "Overclocking needs the AC adapter and at least 40% battery" until the next AC change, sleep
  or restart of the app. Choosing one now checks the battery at that moment.

## 0.2.0 (2026-11-03)

- **Renamed to Rusty Predator** (it was Predator Lite). The program is now `RimePilot.exe`
  and the project is at <https://github.com/yavcsd/rusty-predator>. Settings move to
  `%APPDATA%\RustyPredator` at the first start. To update, see
  [the installation guide](docs/installation.md#updating).

## 0.1.1 (2026-10-30)

- **Fixed:** the GPU mode box showed *Discrete only* at start while the laptop ran in Hybrid. The
  firmware reports Discrete after every start on the PT515-51, so the box now shows the mode
  Windows is running in, or the one chosen since Windows started. A switch is always written to
  the firmware, even when it already reports that mode.
- `--status` reports the running GPU mode next to the firmware value.
- **Docs:** on the PT515-51 a full shutdown turns the firmware's Win key lock back on (a
  restart doesn't). Predator Lite turns it off again when it starts and after sleep; the user
  guide now says so and points to starting it at logon.

## 0.1.0 (2026-10-29, first public release)

- **Monitoring:**
  - CPU, GPU and system temperatures.
  - RPM and real duty cycle of all three fans.
- **Fans:**
  - Auto, Max or Custom per group, with Custom calibrated to real duty.
  - CoolBoost.
- **Modes:**
  - Turbo (also from the physical Turbo button).
  - Balanced and Eco, with software fan curves.
  - Eco also turns Turbo Boost off through its own power plan and caps the GPU clock via
    `nvidia-smi`.
- **GPU and display:**
  - GPU overclock levels.
  - GPU mode (Hybrid / Discrete only) with a restart prompt.
  - LCD overdrive.
  - Battery rule for overclocking.
- **Keyboard:**
  - Zone RGB (up to 4 zones), static and the firmware effects.
  - Win key lock.
  - Backlight off when idle.
- **System:**
  - Boot animation and sound.
  - USB charging when off.
- **Buttons and tray:**
  - PredatorSense button: toggles the window, and can start the app with the setup script.
  - Tray icon and menu.
- **Settings:**
  - Saved in `settings.ini` and restored at start and after sleep.
  - Firmware-owned settings are read, never overwritten.
  - The keyboard lighting is left as it is until you change it in the app (the firmware can't
    report its effect).
- **Tools:**
  - Setup scripts for start at logon and the PredatorSense button.
  - Read-only `--status` report.
