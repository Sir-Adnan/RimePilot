# Adding laptop support

## Boundaries

1. `src/device.rs` reads the Windows BIOS manufacturer, product, family and BIOS version. The vendor-specific family aliases in `src/device/catalog.rs` cannot grant control. Only exact, reviewed identities select a write-capable profile. Do not use a substring of a model ID or a marketing family as write authorization.
2. `src/gui/inspection.rs` constructs a read-only report and accepts only the initial handshake and appearance preferences. It never starts the tray controller, restores hardware settings, changes power plans, remaps keys or subscribes to vendor events.
3. `src/device/acer.rs` translates dashboard commands to the Acer controller and projects state and capabilities back to the dashboard. The controller's Backend trait, protocol enums, slot map and calibration tables are Acer-specific. A different vendor needs a separate adapter. Do not emulate Acer firmware methods for ASUS.
4. `src/gui/view.rs` embeds local UI assets, rejects subsequent top-level navigation, disables external drops and popups and hands a bounded command queue to the window loop. No host objects or raw shell / firmware entry points are exposed.
5. `src/gui/dashboard.rs` dispatches commands, synchronizes state and handles preference storage, sampling and the compact window. Both interfaces use snapshots from the separate [hardware process](process-boundary.md). It owns the controller, WMI events, power checks and curve deadlines.
6. `ui/` separates effects, presentation helpers, overview, curve editor, lighting, secondary pages and event dispatch. The browser simulator is excluded from the native binary. Hardware replies are authoritative. Missing readings use a dash and unsupported settings stay out of the main pages.

## Bring-up checklist

| Stage | Minimum evidence | Allowed behavior |
|---|---|---|
| Identified | Vendor, exact model, family, BIOS version supplied separately if needed | Identity and local report |
| Probe | Reviewed read-only methods and a redacted capture for that machine | Feature inventory, no restore |
| Monitor | Sensor mapping, units, missing-data semantics, sleep and AC tests | Validated telemetry only |
| Control | Per-feature range, calibration, supported combinations, failure handling, rollback and physical read-back | Only reviewed functions on exact IDs |

Collect reports using `RimePilot.exe --inspect` or `--status report.txt`. Do not request serial numbers. A successful probe alone is insufficient. Keep sanitized results in model-specific test fixtures and cover missing sensors, sparse keyboard zones, low battery, resume, disconnection, non-matching models and rejected writes. Never run the hardware-writing research examples as part of CI.

For another Acer device, first compare slot groups, real duty mapping, sensor keys, supported profiles, MUX behavior and keyboard protocol. Make calibration, curves and button codes explicit per model before enabling writes. Allocate a separate settings namespace for every new profile. Keep the legacy settings path for PT515-51. Validate a single feature at a time. Record the firmware revision and evidence in the support matrix.

For ASUS ROG/TUF, start with an independent read-only provider for one exact machine. Define its actual modes and supported controls. Extract a shared high-level operations interface when a second implementation exists. The current two-group fan editor, zone bitmask and three performance modes are still Acer-specific. Use typed device descriptors for variable fan groups, units and supported ranges before exposing another vendor's controls.

## Next priorities

- Record reviewed BIOS versions with fixture evidence for each model. The dashboard currently shows the reported revision without claiming a firmware-specific match.
- Sign the executable and audit the Windows process boundary before wider distribution.
- Measure idle CPU, memory including WebView2, wake latency and curve timing on hardware.
- Prioritize recovery and explainability before automatic game switching. Add opt-in per-game rules only with a visible preview, conflict policy, power checks, manual override and restoration on game exit.
- Test on 125–200% DPI, both writing directions, keyboard navigation, reduced motion and mixed monitor sizes. Expand the translation catalog to native diagnostics and the classic fallback.

## UI smoke test

With Node, Playwright and Edge installed, run `node tests/ui.cjs` from the root. To isolate test dependencies, use `npm install --prefix target/ui-test playwright@1.62.1` and set `$env:NODE_PATH="$PWD\target\ui-test\node_modules"`. Set `FC_BROWSER=chrome` to use Chrome. Set `FC_SHOTS=1` to save screenshots under target. This test uses the standalone preview. The ignored Rust smoke test checks that a hidden WebView2 instance can load the actual embedded dashboard and receive a simulated controller snapshot.
