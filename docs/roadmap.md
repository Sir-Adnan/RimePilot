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

## Next priorities

| Area | Evidence required |
| --- | --- |
| Device support | Use the [bring-up checklist](device-support.md#bring-up-checklist) for each Acer and ASUS model. Preserve read-only access until individually validated. |
| Desktop quality | Review bilingual layout, mixed DPI, motion at 144 and 165 Hz, and the [benchmark matrix](performance-validation.md). |
| Distribution | Verify a real upgrade and rollback on a clean Windows installation. Sign future builds when a publisher certificate is available. |
