# RimePilot development plan

## Current release

Version 0.3.3 adds a model catalog, battery history, rule previews and interactive comparisons to the native Windows dashboard. See [release history](../CHANGELOG.md) for previous milestones.

## Phase 7.2 · Smooth rendering

Compare the current release and the working build on the same display. Record P95 and P99 renderer intervals, interaction rate, idle resource use and the separate rendering stages. See [measurements and limitations](performance-validation.md#phase-72--smooth-rendering).

## Phase 8.1 · Hardware validation

Run the [read-only field check](device-support.md#read-only-field-check) separately from the [control matrix](safe-recovery.md#physical-validation-still-required). Test ignored commands, lost slots and interrupted sensor recovery in simulation. Physical write validation remains a separate step on a dedicated machine.

## Phase 8.2 · Smart Battery Care

The [battery panel](battery-care.md) separates Windows telemetry, event-driven reminders and explicit Acer policy changes. Validate physical cutoff and restoration on each candidate before promoting the feature to stable.

## Phase 8.3 · Smart Profiles 2.0

[Smart Profiles 2.0](gaming.md#smart-profiles-20) can follow an exact game match, power availability and sustained CPU or GPU heat. Validate transitions with an independent power and temperature log on real hardware before expanding automatic control.

## Phase 8.4 · Device expansion

The [device catalog](device-support.md#model-catalog) covers 15 Acer and 10 ASUS identities. Validate inventory on individual machines before adding telemetry. Start with a Helios Neo PHN16-71, Nitro AN515-58, ROG GA402RJ and TUF FX507ZM. Check driver status and report filtering independently from physical controls.

## Phase 8.5 · Premium UI and motion

The [native dashboard](native.md#smooth-interactions) adapts to available readings, distinguishes charge states and links chart cursors. Compare Smooth against 8.4 on the same display with the same power source. Include a separate pass with real fan readings before drawing conclusions about active cooling sessions.

## Phase 8.6 · Charts, gaming and personalization

Compare equal time windows, inspect the detailed HUD and try the three dashboard layouts. The fan illustration uses a shared texture baked from a swept blade surface. Check [motion measurements](performance-validation.md) separately from actual gameplay.

## Phase 9.1 · Resident control engine

The [tray host now owns the writable session](developer-guide.md#control-ownership-in-the-development-build). Verify cancellation and interrupted access, rule changes, modal holds, resume and manual overrides with a simulated transport before testing hardware. The dashboard shows the confirmed access state in English and Persian.

## Phase 9.2 · Dashboard parking

The [dashboard can exit and reconnect](native.md#native-tray-lifecycle) during an approved session. Verify process identity, recent charts and error reporting across each transition. Compare the entire process group using the [session sampler](performance-validation.md#measuring-an-existing-session). Game tracking still needs the renderer. Service installation and automatic control at startup are separate milestones.

## Phase 9.3 · Optional Windows service

The [service build](windows-service.md) added on-demand hardware control for one authorized account and a bilingual Settings panel.

## Phase 9.4 · Full setup and sign-in

The [machine-wide MSI](installation.md#upgrading-to-034) includes the service and a desktop shortcut by default. Automatic control at sign-in requires the installed service. The tray can start control in Auto on AC or on both power sources after opt-in. See the [field checklist](windows-service.md#validation-before-release) for hardware validation and remaining tests.

## Phase 9.5 · First run and distribution

Bilingual Full setup, a separate portable control helper and a first-run profile and startup selector. [Field measurements](performance-validation.md#phase-95--installed-service-on-triton-500) cover service-backed Auto on AC and a dashboard round trip. Extend physical validation to other firmware before enabling more adapters.

## Phase 9.6 · Smart startup and quick tray

[Last on AC](windows-service.md#at-windows-sign-in) restores a standard Eco or Balanced preset under the same device, power, conflict and recovery checks as Auto. The [native tray menu](native.md#tray-menu) reads sensors on demand and can change presets while the dashboard is parked. [Auto on AC passed a real Windows restart](performance-validation.md#auto-on-ac-after-a-windows-restart) on the PT515-51. Physical tests of Last on AC, battery startup and tray preset changes remain open.

## Phases 9.7–9.9 · Compatibility, setup and release

The [catalog](device-support.md#model-catalog) covers 39 Acer and ASUS identities. Hardware filters preserve unknown results and the dashboard gives model-specific next steps. The [installer](installation.md#upgrading-to-034) explains the service and desktop shortcut in both languages, with a separate first-run session and sign-in choice. The app and service independently check the registered controller. Test automation avoids registering a notification icon per benchmark path.

## Next priorities

| Area | Evidence required |
| --- | --- |
| Device support | Use the [bring-up checklist](device-support.md#bring-up-checklist) for each Acer and ASUS model. Preserve read-only access until individually validated. |
| Desktop quality | Review bilingual layout, mixed DPI, motion at 144 and 165 Hz, and the [benchmark matrix](performance-validation.md). |
| Distribution | Verify a real upgrade and rollback on a clean Windows installation. Sign future builds when a publisher certificate is available. |
