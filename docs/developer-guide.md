# Developer guide

- [Code layout](#code-layout)
- [How a change reaches the firmware](#how-a-change-reaches-the-firmware)
- [Building and testing](#building-and-testing)
- [Measuring app usage](#measuring-app-usage)
- [Research tools](#research-tools)
- [Adding support for another laptop](#adding-support-for-another-laptop)
- [Conventions](#conventions)
- [Making a release](#making-a-release)

## Code layout

Read [device support](device-support.md) first for the dashboard, inspection path and current adapter boundary. The crate name remains `rusty-predator` for source compatibility.

RimePilot is a library crate (`src/lib.rs`) plus a thin binary (`src/main.rs`). Both graphical interfaces run as the caller. The [hardware session](process-boundary.md) is a separate process.

| File | Role |
|---|---|
| [`src/protocol.rs`](../src/protocol.rs) | Bit-level encoding of the firmware calls: input layouts, output decoding, the fan duty calibration. Pure functions, no I/O. See [firmware-interface.md](firmware-interface.md). |
| [`src/controller.rs`](../src/controller.rs) | `Controller`: turns `Settings` into firmware calls. Capability detection, Turbo / Balanced / Eco, battery rule, Turbo button, fan curve ticks, rollback on failure. Contains the `mock` firmware and most unit tests. |
| [`src/settings.rs`](../src/settings.rs) | `Settings` (what the user chose) and the `settings.ini` format: lenient parsing, old keys, migrations. |
| [`src/fan_curve.rs`](../src/fan_curve.rs) | `FanCurve` (validated points) and `FanTrack` (smoothing, hysteresis, gradual ramp-down). |
| [`src/eco_limits.rs`](../src/eco_limits.rs) | Eco's Windows-side limits: the "RimePilot Eco" power plan and the `nvidia-smi` clock cap. |
| [`src/wmi.rs`](../src/wmi.rs) | COM/WMI plumbing: connecting to `ROOT\WMI`, calling methods with the right argument types, event subscriptions. |
| [`src/gui.rs`](../src/gui.rs) | The window and tray icon, in Win32 with an embedded WebView2 dashboard and classic fallback, timers, hardware-button input, single-instance handling. |
| [Window](../src/gui/window.rs) and [tray](../src/gui/tray.rs) | Window sizing, Quick panel placement, visibility and the notification icon. [Desktop actions](../ui/desktop.js) owns shortcuts and preferences. |
| [Resource counters](../src/gui/resources.rs) and [sensor worker](../src/gui/inspection.rs) | Standard-user monitoring, visibility control, model and layout checks. |
| [Charts](../ui/charts.js) and [monitoring cards](../ui/monitor.js) | Timestamp selection, gaps, units, battery display and localized status. |
| [Model catalog](../src/device/catalog.rs), [ASUS inventory](../src/device/asus.rs) and [report](../src/device/report.rs) | Exact IDs, family hints, isolated PnP inventory and the native report field list. |
| [Access flow](../prototypes/slint/src/hardware/access.rs) and [compatibility](../prototypes/slint/src/hardware/compatibility.rs) | Slint confirmations, conflict checks, battery report and feature availability. |
| [Hardware session](../src/broker/session.rs) and [ownership record](../src/broker/recovery.rs) | Shared controller loop, interrupted sessions, fan readback and [recovery tests](../src/broker/recovery_tests.rs). |
| [Conflict hints](../src/gui/conflicts.rs) | Local process-name check before requesting a hardware session. |
| [`src/status_report.rs`](../src/status_report.rs) | `--status`: a read-only report built from `Get*` calls only. |
| [`src/system.rs`](../src/system.rs) | Small Windows helpers: starting System32 programs without a console window, reading the power status. |
| [`examples/`](../examples) | Research and test tools, not shipped. See [below](#research-tools). The capture tools share `examples/common/`. |
| [`tools/`](../tools) | PowerShell setup scripts for start at logon and the PredatorSense button. |

## How a change reaches the firmware

1. A control sends a high-level request via `gui/remote.rs` or the [Slint bridge](../prototypes/slint/src/hardware.rs). The helper dispatches the validated request through the model adapter to a controller setter.
2. The setter checks the capability and the value range. It then changes `Settings` inside
   `update`, which calls `apply(parts)` for the affected parts only (`part::FANS`, …).
3. `apply` derives what the firmware should hold. For example, Turbo forces the fans to Max and
   battery power forces the GPU to Normal. It reads each value first and writes only what
   differs.
4. If the firmware rejects a write, `update` restores the previous `Settings` and applies those
   again.
5. On success, `broker/session.rs` saves `Settings` to `settings.ini`.

The helper records ownership before fan and profile writes. A failed critical operation ends control and triggers [Safe Recovery](safe-recovery.md). Pending cleanup runs before any saved settings and consumes that approved connection. For a clean start and after successful resume checks, `Controller::restore` re-applies saved settings (`part::RESTORE`).
Firmware-owned settings (`part::FIRMWARE_OWNED`: LCD overdrive, boot animation, USB charging)
are read with `sync_firmware_owned` instead. The keyboard lighting is skipped until the user has
set it in the app (`Settings::restore_kb_lighting`), because its effect can't be read back.

The `Backend` trait is the only way the controller talks to hardware. The real one is
`wmi::Wmi`; the tests use `controller::mock::Mock`. It answers from replies captured on a
PT515-51 and remembers writes the way the firmware does.

## Building and testing

The optional command `cargo test --lib -- --ignored --test-threads=1` runs desktop tests on Windows with WebView2 and Explorer. It briefly shows a test window and tray icon. The tests use simulated data and leave the hardware helper closed. With Playwright installed, run `node tests/ui.cjs` for browser checks. Set `FC_BROWSER=chrome` to use Chrome instead of Edge.

Requirements: Windows 10/11 and Rust stable with the MSVC toolchain (`rustup default
stable-x86_64-pc-windows-msvc`).

```
cargo fmt                     # rustfmt.toml: 120 columns
cargo test                    # unit tests: no admin rights, no hardware access
cargo clippy --all-targets    # perf, style, complexity, pedantic: must be warning-free
cargo build --release         # target\release\RimePilot.exe
cargo build --release --examples
```

- The release profile optimises for size: `opt-level = "s"`, LTO, `panic = "abort"`, stripped
  symbols.
- `.cargo/config.toml` links the C runtime statically, so the exe runs without the Visual C++
  redistributable.
- **The release exe can't be rebuilt while RimePilot is running.** Windows locks it. Exit it
  from the tray first.

For isolated browser checks, install Playwright with `npm install --prefix target/ui-test playwright@1.62.1` and set `$env:NODE_PATH="$PWD\target\ui-test\node_modules"`. Use `FC_SHOTS=1` to capture the simulated dashboard under target. The native tests exercise the embedded page, frame style, tray and window lifecycle.

## Measuring app usage

The [native Slint desktop](../prototypes/slint/README.md) has a separate build, lockfile and comparison harness. It imports this library with default features disabled. The default `desktop` feature builds the original executable and includes WebView2. Shared inspection and conflict checks live in `src/inspection.rs` and `src/conflicts.rs`. Its private working set measurements use a different counter from the summed working sets below.

Use the [native validation guide](performance-validation.md) for Slint. It covers reproducible monitoring runs and lifecycle checks. The following commands apply to the original desktop build.

Start a single dashboard and wait for startup to finish. In a second PowerShell window, run one command per scenario. For Tray, hide the window before sampling. For Gaming, start the game yourself and use a repeatable scene. Record whether the dashboard is visible and whether a control session is active. The scenario name only labels the measurement.

```powershell
.\tools\measure-usage.ps1 -Scenario Idle -Seconds 60
.\tools\measure-usage.ps1 -Scenario Tray -Seconds 60
.\tools\measure-usage.ps1 -Scenario Gaming -Seconds 60
```

The script samples RimePilot and descendant WebView2 processes about once a second. CPU reflects processor time deltas as a percentage of available logical processors. Working sets are summed in MiB, so shared pages can be counted more than once. Short-lived processes and a WebView2 process shared with another window can affect the totals. Use `-ProcessId` to restrict the measurement to one root and its descendants. The default includes all RimePilot processes. Compare repeated runs under the same conditions. No samples leave the machine.

## Research tools

The programs in `examples/` were used to decode the firmware. They are useful when bringing up
another model. All of them need an elevated prompt (`target\release\examples\<name>.exe
<report-file>`), and they write a text report.

| Tool | Writes to firmware? | What it does |
|---|---|---|
| `capture_button_inputs` | no | 30 s capture of every source a hardware button could use: all `ROOT\WMI` events, non-typing keys, raw HID input |
| `capture_hotkeys` | no | 30 s capture of `APGeEvent` events and non-typing keys. Letters, digits and punctuation are never logged. |
| `watch_turbo_state` | no | Polls the Turbo-related firmware state every 200 ms for 40 s and logs each change |
| `system_integration_test` | no firmware writes; changes the power plan, restored at the end | Live WMI connection and every read the app makes, the `APGeEvent` subscription, Eco's power plan (created, activated, Turbo Boost off, user plan restored, old plan name renamed, lost record) and the `nvidia-smi` clock lock, all checked with `powercfg`. Close RimePilot first. |
| `hardware_write_test` | **yes**, restored at the end | Drives the real `Controller`: Turbo on and off, fans Max and Auto, a zone color. Every write is checked with a read-back. Close RimePilot first. |
| `turbo_event_test` | **yes**, switched off at the end or when its window is closed | Switches Launch Manager mode on, logs `APGeEvent` and Turbo flag changes for 30 s while you press Turbo, then switches it off. `turbo_event_test.exe off` only switches it off. Waits for RimePilot to close. |

`RimePilot.exe --status report.txt` is the first thing to run on a new machine. It only
reads.

## Adding support for another laptop

Follow the [bring-up checklist](device-support.md#bring-up-checklist) for evidence and profile gates. Document firmware calls in [the protocol reference](firmware-interface.md), add mock fixtures and test read-back and recovery on the exact target. Keep read-before-write behavior for Acer misc settings. Never write raw EC registers.

## Conventions

- `protocol.rs` holds encodings only, each with a doc comment saying where it came from and how
  it was verified, plus a unit test with captured values.
- Every firmware write path in `controller.rs` gets a mock test, including the failure and
  rollback case.
- Settings keys are stable. When one changes, `settings::parse` keeps reading the old name (see
  the "old" tests in `settings.rs`).
- Comments explain *why*, record hardware findings, and avoid restating the code.
- `cargo fmt --check`, `cargo test` and `cargo clippy --all-targets` must pass with no warnings.
  CI runs all three on every push.
- Clippy runs the `perf`, `style`, `complexity` and `pedantic` groups, set in the `[lints]`
  table of `Cargo.toml`, so plain `cargo clippy` uses them. No lint is allowed crate-wide, so
  `cargo clippy --all-targets -- -W clippy::perf -W clippy::pedantic -W clippy::style
  -W clippy::complexity` gives the same, empty, result. CI runs that command with `-D warnings`.
  - Conversions between integer types use `From` / `TryFrom`, `to_le_bytes` (see
    `protocol::byte`) or `cast_signed` / `cast_unsigned`.
  - The few intended lossy casts live in small helpers with a local `#[allow(..., reason = ...)]`:
    `system::size_u32`, `protocol::round_to_u8`, and `loword`, `hiword`, `row_id`, `fan_row`
    and `scale_px` in `gui.rs`.
  - Every public function that returns a `Result` has an `# Errors` section.
  - `clippy.toml` lists product names that may appear in doc comments without backticks.

## Making a release

1. Set the same stable three-part version in both Cargo manifests and lockfiles. Update the classic app.manifest, README, install links and CHANGELOG. The native executable gets Windows version metadata from Cargo.
2. Run the core checks above. In PowerShell 7 build and test the native client with `.\prototypes\slint\build.ps1 -Test -Desktop -Lint`. The desktop tests require an interactive Windows session.
3. Run `.\packaging\build.ps1` and `.\packaging\test.ps1`. The first downloads a pinned WiX archive into target if needed. The second extracts the MSI without registering a product and compares all eight payload files with the ZIP. In a clean Windows profile verify Start, the installed version, upgrade, rollback and removal. The optional signing path accepts a certificate thumbprint and HTTPS timestamp URL when signtool is on PATH. Never check in a private key.
4. The manual [package workflow](../.github/workflows/release.yml) prepares artifacts for review. It does not publish on tag pushes. Use a matching vX.Y.Z tag and attach the reviewed MSI, ZIP and SHA256SUMS.txt together to the GitHub release. Verify GitHub asset digests and the manual update check after publication. Only the exact versioned MSI filename is accepted by the updater.
