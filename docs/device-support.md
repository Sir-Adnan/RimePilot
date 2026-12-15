# Adding laptop support

## Support matrix

| Provider | Read access with a standard Windows account | Controls |
| --- | --- | --- |
| Windows | SMBIOS, CPU load, physical memory, power and battery where reported | None |
| ASUS ROG / TUF | Windows counters and an independent Windows PnP check for the ASUS System Control Interface | None |
| Acer family probe | Windows data and a feature inventory when readable | None |
| Acer PT515-51 | Windows data and live Acer telemetry if the three fan slots and both temperature sensors match | Only after separate approval and an independent layout check |

When `--inspect` is used, the entire window stays read-only for hardware. A failed probe yields an unknown result. No new laptop profile is authorized by telemetry.

## Model catalog

[Exact profiles](../src/device/catalog.rs) use a built-in ID for each reviewed identity string. The following entries are tested with synthetic name fixtures. Physical behavior on the seven inventory-only targets remains unverified.

| Series | Product codes | Current path |
| --- | --- | --- |
| Predator Triton | PT515-51 | Three-slot layout and CPU/GPU check before control |
| Predator Triton | PT515-52 | Acer read-only inventory |
| Predator Helios / Neo | PH315-54, PHN16-71 | Acer read-only inventory |
| Nitro / Nitro V | AN515-58, ANV15-51 | Acer read-only inventory |
| ROG Zephyrus / TUF Gaming | GA402RJ, FX507ZM | [ASUS adapter](../src/device/asus.rs), Windows PnP inventory only |

A recognized family can still receive inventory without an exact profile. A missing driver name or a failed check cannot establish what the firmware supports. Only the PT515-51 can load or save hardware settings. Its [migration](settings-file.md) preserves the old configuration.

In the native **System** view, **Detected** means an inventory response was available. **Supported** requires the active controller snapshot. **Unverified** means a capability has no reliable evidence. A reported absence is **Unavailable**. A Windows GPU temperature is independent of the Acer sensor map. Battery health uses the Windows aggregate full-charge capacity divided by design capacity, rounded to the nearest percent. It can exceed 100% and differs from the current charge. Partial or implausible data yields a dash. Charge limits remain locked.

**Review report** shows a [projected JSON summary](../src/device/report.rs) before copying. The native summary excludes raw SMBIOS fields, IDs outside the catalog, account data, games, settings, errors, battery details and live readings. Supply the precise product code and firmware revision separately when useful. No upload is performed.

## Fan layout

Only the exact `acer-pt515-51` profile offers **Cooling → Fan layout**. This read-only diagram uses the group assignments in [protocol.rs](../src/protocol.rs) and the underside orientation in the [PT515-51 teardown](https://www.overclockers.ua/notebook/acer-predator-triton-500-pt515-51/all/). The [Triton 500 review](https://www.ultrabookreview.com/24809-acer-triton-500-review/) also describes one CPU fan and a pair for the GPU. The two GPU readings follow telemetry order. Positions within the pair, vent dimensions and pipe routing are schematic. The view creates no additional polling or control capability.

![Cooling layout on a PT515-51 in read-only inspection](images/slint-fan-layout.png)

## Boundaries

1. `src/device.rs` reads the Windows BIOS manufacturer, product, family and BIOS version. The vendor-specific family aliases in `src/device/catalog.rs` cannot grant control. Only exact, reviewed identities select a write-capable profile. Do not use a substring of a model ID or a marketing family as write authorization.
2. `src/inspection.rs` runs the vendor probe off the window thread. Only one request may be outstanding. After six seconds the view clears stale values, and a late reply is discarded. Windows polling in `src/gui/resources.rs` remains independent. The shared window and tray accept local window actions and appearance preferences. Inspection never starts the helper, restores hardware settings, changes power plans, registers hotkeys or subscribes to vendor events.
3. `src/device/acer.rs` translates dashboard commands to the Acer controller and projects state and capabilities back to the dashboard. The controller's Backend trait, protocol enums, slot map and calibration tables are Acer-specific. A different vendor needs a separate adapter. Do not emulate Acer firmware methods for ASUS.
4. `src/gui/view.rs` embeds local UI assets, rejects subsequent top-level navigation, disables external drops and popups and hands a bounded command queue to the window loop. No host objects or raw shell / firmware entry points are exposed.
5. `src/gui/dashboard.rs` dispatches commands and handles preferences. The window and tray modules own desktop actions. Both interfaces use snapshots from the separate [hardware process](process-boundary.md). It owns the controller, WMI events, power checks and curve deadlines.
6. `ui/` separates effects, presentation helpers, overview, curve editor, lighting, secondary pages and event dispatch. The browser simulator is excluded from the native binary. Hardware replies are authoritative. Missing readings use a dash and unsupported settings stay out of the main pages.

## Bring-up checklist

| Stage | Minimum evidence | Allowed behavior |
|---|---|---|
| Identified | Vendor, exact model, family, BIOS version supplied separately if needed | Identity and local report |
| Probe | Reviewed read-only methods and a redacted capture for that machine | Feature inventory, no restore |
| Monitor | Sensor mapping, units, missing-data semantics, sleep and AC tests | Validated telemetry only |
| Control | Per-feature range, calibration, supported combinations, failure handling, rollback and physical read-back | Only reviewed functions on exact IDs |

Collect reports using `RimePilot.exe --inspect` or `--status report.txt`. Do not request serial numbers. A successful probe alone is insufficient. Keep sanitized results in model-specific test fixtures and cover missing sensors, sparse keyboard zones, low battery, resume, disconnection, non-matching models and rejected writes. Never run the hardware-writing research examples as part of CI.

For another Acer device, first compare slot groups, real duty mapping, sensor keys, supported profiles, MUX behavior and keyboard protocol. Make calibration, curves and button codes explicit per model before enabling writes. Allocate a separate settings namespace for every new profile. Reserve the original settings import for PT515-51. Validate a single feature at a time. Record the firmware revision and evidence in the support matrix.

For ASUS ROG/TUF, extend the independent inventory adapter with evidence from one exact machine. Define its actual modes and supported controls. Extract a shared high-level operations interface when a second implementation exists. The current two-group fan editor, zone bitmask and three performance modes are still Acer-specific. Use typed device descriptors for variable fan groups, units and supported ranges before exposing another vendor's controls.

## Validation and next steps

The Windows release check on a PT515-51 opened the Slint access sheet in Smooth mode in both English and Persian. The dashboard stayed responsive and Escape returned to monitoring. The System view received both battery capacities. This test stopped before Windows approval. Synthetic tests cover alias collisions, incomplete pipe replies, missing activation acknowledgement, mismatched roles, profile import and report filtering.

For a field check, first open the native app normally and dismiss the guide with Escape. Next, cancel the Windows prompt and confirm the dashboard remains usable. Check sensor-only access before requesting control. Verify that only the helper is elevated and the model folder contains the expected imported settings after activation. End control and check [recovery](safe-recovery.md). For new models compare the read-only inventory against known hardware, with no control session.

Follow the [test and measurement procedures](developer-guide.md#building-and-testing) and [roadmap](roadmap.md). Include real hardware and BIOS evidence before promoting any model. Check both languages and mixed DPI settings.
