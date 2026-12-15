# Adding laptop support

## Support matrix

| Provider | Read access with a standard Windows account | Controls |
| --- | --- | --- |
| Windows | SMBIOS, CPU load, physical memory, power and battery where reported | None |
| ASUS ROG / TUF | Windows counters, ASUS System Control Interface presence and driver status from Windows PnP | None |
| Acer family probe | Windows data and a feature inventory when readable | None |
| Acer Nitro AN515-57, AN517-54 | Same as family probe, plus an optional separately approved charge policy read | None |
| Acer Nitro AN515-58, Nitro ANV15-51, Predator PHN16-71 | Same as family probe | Separate [battery policy](battery-care.md) only after a successful firmware check and explicit approval |
| Acer PT515-51 | Windows data and live Acer telemetry if the three fan slots and both temperature sensors match | Only after separate approval and an independent layout check |

When `--inspect` is used, the entire window stays read-only for hardware. A failed probe yields an unknown result. No new laptop profile is authorized by telemetry.

## Model catalog

RimePilot 0.3.5 has 39 [exact profiles](../crates/hardware/src/device/catalog.rs). Each uses a built-in ID for game rules and battery history. Only the original PT515-51 has a gaming controller. The other 38 are tested with synthetic identity fixtures. Physical behavior on those machines remains unverified. The battery check has its own independent allowlist.

| Series | Product codes | Current path |
| --- | --- | --- |
| Predator Triton | PT515-51 | Three-slot layout and CPU/GPU check before control |
| Predator Triton | PT515-52, PT14-51, PT315-53, PT516-52S | Acer read-only inventory |
| Predator Helios | PH315-53, PH315-54, PH315-55, PH317-55, PH16-71, PH16-72, PH18-71, PH18-72 | Acer read-only inventory |
| Predator Helios Neo | PHN16-71, PHN16-72, PHN18-71 | Acer read-only inventory |
| Nitro / Nitro V | AN16-41, AN16-51, AN515-45, AN515-57, AN515-58, AN517-54, AN517-55, ANV15-41, ANV15-51 | Acer read-only inventory |
| ROG Zephyrus | GA402RJ, GA402XV, GA403UV, GA403UI, GU605MI | Windows PnP inventory |
| ROG Strix | G614JV, G614JI, G834JY | Windows PnP inventory |
| TUF Gaming | FX507ZM, FX507VV, FX507ZI4, FA507XI, FA507NV, FA617NS | Windows PnP inventory |

### Evidence for the expanded catalog

Public identity records for the 14 models added in 0.3.4 are grouped below. Recognition uses the exact product aliases in the catalog. These records establish names only.

- Acer Triton and Helios · [PT516-52S](https://browser.geekbench.com/v6/compute/5663333), [PT315-53](https://browser.geekbench.com/v5/compute/3380681), [PH315-55](https://browser.geekbench.com/v7/cpu/1094247), [PH317-55](https://browser.geekbench.com/v5/cpu/7646026), [PH18-72](https://browser.geekbench.com/v6/cpu/19148833), [PHN18-71](https://browser.geekbench.com/v6/compute/4353605)
- Acer Nitro · [ANV15-41](https://browser.geekbench.com/v7/cpu/1086968), [AN515-45](https://browser.geekbench.com/v7/gpu/213045), [AN517-55](https://browser.geekbench.com/v6/cpu/17162772), [AN16-51](https://browser.geekbench.com/v7/gpu/457468)
- ASUS ROG and TUF · [G614JI](https://browser.geekbench.com/v7/gpu/485528), [GA403UI](https://browser.geekbench.com/v6/compute/6995357), [FX507ZI4](https://browser.geekbench.com/v6/compute/4644823), [FA507XI](https://browser.geekbench.com/v7/cpu/1059095)

Earlier Acer product strings occur in the upstream [Acer WMI model table](https://github.com/torvalds/linux/blob/master/drivers/platform/x86/acer-wmi.c) or the [Acer battery table](https://github.com/torvalds/linux/blob/master/drivers/platform/x86/acer-wmi-battery.c). Only product names inform recognition. Linux driver behavior cannot validate Windows hardware controls.

Public system records supply the full ASUS product aliases for [GA402XV](https://browser.geekbench.com/v7/gpu/481047), [GA403UV](https://browser.geekbench.com/v6/compute/6972629), [GU605MI](https://browser.geekbench.com/v7/cpu/4341), [G614JV](https://browser.geekbench.com/v6/cpu/19595832), [G834JY](https://browser.geekbench.com/v5/compute/6816092), [FX507VV](https://browser.geekbench.com/v4/compute/5329743), [FA507NV](https://browser.geekbench.com/v4/compute/5332601) and [FA617NS](https://browser.geekbench.com/v6/cpu/19573137). Matching requires the complete product alias or the exact short code with a recognized manufacturer. Added suffixes and mismatched codes cannot select that profile.

The [ASUS adapter](../crates/hardware/src/device/asus.rs) checks only present devices whose names begin with ASUS System Control Interface. A single result with [ConfigManagerErrorCode](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-pnpentity) zero means Windows reports no configuration error. A nonzero code suggests checking Device Manager. A missing property, multiple instances or a failed query leave driver health unverified. Use **Scan again** after a driver change. The check runs once per scan, with no background driver polling.

## Device compatibility

![Device compatibility in the English Pearl theme](images/slint-device.png)

[Persian layout in the Amber theme](images/slint-device-fa.png)

Select **Status** to see how closely the identity matches and which interfaces responded. **Hardware** filters checks by detected features (including active support), explicit unavailability or missing evidence. The counts describe individual checks. They do not measure a laptop’s compatibility as a percentage. Status guidance covers Windows permissions, layout mismatches and ASUS driver issues. **Controls** shows relevant system options when an Acer adapter is present. The laptop illustration is generic. All displayed model data comes from the current device.

A recognized family can still receive inventory without an exact profile. A missing driver name or a failed check cannot establish what the firmware supports. Only the PT515-51 can load or save hardware settings. Its [migration](settings-file.md) preserves the old configuration.

In the native **System** view, **Detected** means an inventory response was available. **Supported** requires the active controller snapshot. **Unverified** means a capability has no reliable evidence. A reported absence is **Unavailable**. A Windows GPU temperature is independent of the Acer sensor map. [Smart Battery Care](battery-care.md) shows estimated health separately from charge. A verified battery policy is shown as **80% active** or **Device default**.

**Review report** shows a [projected JSON summary](../crates/hardware/src/device/report.rs) before copying. The native summary excludes raw SMBIOS fields, IDs outside the catalog, account data, games, settings, raw errors, battery details and live readings. Supply the precise product code and firmware revision separately when useful. No upload is performed.

For the same report format from a standard account, run `./scripts/test-hardware.ps1 -Compatibility` from the checkout. Use `-BuildFolder` to select a build. The script redirects `RimePilot.exe --compatibility` and verifies the build hash locally. The command completes at most one standard probe. A successful command means the report was generated. Check `match` for `exact`, `family` or `unknown`, then read `probe` and `features` independently. An empty feature map means no verified evidence. The command rejects extra flags.

To contribute, use the [laptop report template](../.github/ISSUE_TEMPLATE/laptop-report.md). Keep `--identify`, `--status` and sensor logs private unless separately reviewed. Those diagnostics include more data.

## Fan layout

Only the exact `acer-pt515-51` profile offers **Cooling → Fan layout**. This read-only diagram uses the group assignments in [protocol.rs](../crates/core/src/protocol.rs) and the underside orientation in the [PT515-51 teardown](https://www.overclockers.ua/notebook/acer-predator-triton-500-pt515-51/all/). The [Triton 500 review](https://www.ultrabookreview.com/24809-acer-triton-500-review/) also describes one CPU fan and a pair for the GPU. The two GPU readings follow telemetry order. Positions within the pair, vent dimensions and pipe routing are schematic. The view creates no additional polling or control capability.

![Cooling layout on a PT515-51 in read-only inspection](images/slint-fan-layout.png)

## Boundaries

1. `crates/hardware/src/device.rs` reads the Windows BIOS manufacturer, product, family and BIOS version. The vendor-specific family aliases in `crates/hardware/src/device/catalog.rs` cannot grant control. Only exact, reviewed identities select a write-capable profile. Do not use a substring of a model ID or a marketing family as write authorization.
2. `crates/hardware/src/inspection.rs` runs the vendor probe off the window thread. Only one request may be outstanding. After six seconds the view clears stale values, and a late reply is discarded. Windows polling in `crates/monitoring` remains independent. The shared window and tray accept local window actions and appearance preferences. Inspection never starts the helper, restores hardware settings, changes power plans, registers hotkeys or subscribes to vendor events.
3. `crates/hardware/src/device/acer.rs` translates dashboard commands to the Acer controller and projects state and capabilities back to the dashboard. The controller's Backend trait, protocol enums, slot map and calibration tables are Acer-specific. A different vendor needs a separate adapter. Do not emulate Acer firmware methods for ASUS.
4. The [Slint bridge](../crates/app/src/hardware.rs) uses snapshots from the separate [hardware process](process-boundary.md). It owns the controller, WMI events, power checks and curve deadlines.

## Bring-up checklist

| Stage | Minimum evidence | Allowed behavior |
|---|---|---|
| Identified | Vendor, exact model, family, BIOS version supplied separately if needed | Identity and local report |
| Probe | Reviewed read-only methods and a redacted capture for that machine | Feature inventory, no restore |
| Monitor | Sensor mapping, units, missing-data semantics, sleep and AC tests | Validated telemetry only |
| Control | Per-feature range, calibration, supported combinations, failure handling, rollback and physical read-back | Only reviewed functions on exact IDs |

Collect reports using `RimePilot.exe --inspect` or `--compatibility`. Do not request serial numbers. A successful probe alone is insufficient. Keep sanitized results in model-specific test fixtures and cover missing sensors, sparse keyboard zones, low battery, resume, disconnection, non-matching models and rejected writes. Never run the hardware-writing research examples as part of CI.

For another Acer device, first compare slot groups, real duty mapping, sensor keys, supported profiles, MUX behavior and keyboard protocol. Make calibration, curves and button codes explicit per model before enabling writes. Allocate a separate settings namespace for every new profile. Reserve the original settings import for PT515-51. Validate a single feature at a time. Record the firmware revision and evidence in the support matrix.

For ASUS ROG/TUF, extend the independent inventory adapter with evidence from one exact machine. Define its actual modes and supported controls. Extract a shared high-level operations interface when a second implementation exists. The current two-group fan editor, zone bitmask and three performance modes are still Acer-specific. Use typed device descriptors for variable fan groups, units and supported ranges before exposing another vendor's controls.

## Read-only field check

Use a regular Windows account and the native build. The following PowerShell 7 commands assume the default build folder. Supply `-BuildFolder` for another local build. The second command requests Windows approval on an exact PT515-51. Run it only when you want the separate **Read sensors** session.

```powershell
./scripts/test-hardware.ps1 > target/standard.json
./scripts/test-hardware.ps1 -ReadSensors > target/sensors.json
```

The [script](../scripts/test-hardware.ps1) captures JSON from `RimePilot.exe --validate-hardware`, with optional `--read-sensors`. It includes the executable SHA-256, UTC start and child exit code. Exit code 0 means three complete readings and 2 means no complete set. The script preserves both outcomes for comparison. Missing data, permission denial, a cancellation or a timeout cannot count as success. No other profile launches a helper. The check never requests control, restores settings, attempts recovery or uploads data.

| Result | Interpretation |
| --- | --- |
| `permission` | Windows denied access to Acer WMI. Try **Read sensors** if desired. |
| `readings-ok` | Three valid Acer CPU and GPU temperature samples and three fan RPM values per sample. |
| `incomplete` or `lost` | Check the missing channels. Invalid readings are null. |
| `mismatch` | The layout did not match the reviewed hardware. Keep control off. |
| `inventory-only` | There is no approved reader for this device. |
| `cancelled`, `sensor-denied`, `helper-unavailable` or `timeout` | Check approval, driver availability and other sessions before retrying. |

Samples are separated by a two-second wait. Elapsed time includes any approval delay. Fan order is CPU, GPU and third fan. Zero RPM is a possible reading. System temperature is optional. The Windows display fallback is excluded. Utility labels cover only known matches, with null for a failed scan. The result verifies readable data only. It cannot certify cooling, calibration or hardware writes. The [control checklist](safe-recovery.md#physical-validation-still-required) is separate.

## Validation and next steps

In a Phase 8.1 development build on a PT515-51 with BIOS V1.13, the standard worker reported `permission`. After Windows approval, the sensor-only helper returned slot mask 25 and three complete samples with CPU, GPU and system temperatures. Both GPU-side RPM channels returned the same value throughout the short run. Independent readings for those two fans still require confirmation. The Windows plan was Balanced before and after the check. No hardware commands were issued by the test.

The Windows release check on a PT515-51 opened the Slint access sheet in Smooth mode in both English and Persian. The dashboard stayed responsive and Escape returned to monitoring. The System view received both battery capacities. This test stopped before Windows approval. Synthetic tests cover alias collisions, incomplete pipe replies, missing activation acknowledgement, mismatched roles, profile import and report filtering.

For a field check, first open the native app normally and dismiss the guide with Escape. Next, cancel the Windows prompt and confirm the dashboard remains usable. Check sensor-only access before requesting control. Verify that only the helper is elevated and the model folder contains the expected imported settings after activation. End control and check [recovery](safe-recovery.md). For new models compare the read-only inventory against known hardware, with no control session.

Follow the [test and measurement procedures](developer-guide.md#building-and-testing) and [roadmap](roadmap.md). Include real hardware and BIOS evidence before promoting any model. Check both languages and mixed DPI settings.
