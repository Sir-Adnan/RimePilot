# Developing RimePilot

## Code layout

Use the root Cargo workspace and lockfile. All packages share the workspace version. The dashboard and UAC helpers share `RimePilot.exe`. The [Windows service](windows-service.md) builds as `RimePilotService.exe`.

| Package | Responsibility |
| --- | --- |
| [app](../crates/app/src/main.rs) | Slint window, tray host, pages, charts, interactive editors, overlay, diagnostics and updates |
| [service](../crates/service/src/main.rs) | One SCM session, stop and shutdown notifications. No renderer or game tracking |
| [control](../crates/control/src/lib.rs) | Resident session, Smart Profiles, foreground matching and global shortcuts. No Slint or graphics backend |
| [core](../crates/core/src/lib.rs) | Protocol encodings, sensor math and fan curves. No Windows or UI dependencies |
| [hardware](../crates/hardware/src/lib.rs) | Model catalog, inspection, WMI, controller, profile storage and recovery |
| [broker](../crates/broker/src/lib.rs) | Windows approval, local pipe transport, session client and timeouts |
| [load](../crates/load/src/lib.rs) | Allocation-free CPU and RAM counters shared by monitoring and adaptive control |
| [activity](../crates/control/src/activity.rs) | Standard-user activity classification and a reusable Windows GPU counter query. The worker lifetime follows preview or AutoPilot. |
| [display](../crates/control/src/display.rs) | Shared decision logic for battery-only display savings, optional desktop worker and conditional restoration |
| [keyboard timer](../crates/hardware/src/broker/idle_light.rs) | Temporary firmware timeout with expiry and readback, isolated from persisted RGB settings |
| [monitoring](../crates/monitoring/src/lib.rs) | CPU, memory, power and battery samples without a graphics dependency |
| [battery estimates](../crates/app/src/battery/energy.rs) | Session power chart and runtime estimates from existing dashboard reports. No controller access. |
| [reserve policy](../crates/hardware/src/profiles/reserve.rs) | Charge trend from Windows power samples shared by Preview and AutoPilot. No renderer or report worker. |
| [gaming](../crates/gaming/src/lib.rs) | Frame timing capture, ETW worker and frame helper |

[Dashboard](../ui/dashboard.slint) imports shared components, pages, animations and themes. [Build resources](../crates/app/build.rs) embed the Slint files, fonts, application icon, version and standard-user manifest. Keep the notices with the [fonts](../assets/fonts/README.md) and [icons](../assets/icons/LICENSE.txt).

## Control ownership

The [tray host](../crates/app/src/host.rs) and [dashboard](../crates/app/src/hardware.rs) both run as the signed-in user. Full installation uses the service. The portable ZIP uses a same-account UAC helper with its own local pipe. On PT515-51 a managed dashboard can request a session after confirmation. The host can independently start one guarded session on an [explicitly configured sign-in](windows-service.md#at-windows-sign-in). Inspection, benchmarks, sensor-only access and tray-only startup cannot open control.

1. The dashboard sends a request on its inherited output pipe. Window messages carry no hardware commands. [Framing](../crates/app/src/session.rs) preserves the existing two-byte preference codes and single-byte window actions. Control messages add a distinct tag and a bounded length-prefixed JSON payload of at most 32 KiB.
2. On the first explicit request, the host creates a [control worker](../crates/control/src/lib.rs). Its broker client starts the service or portable helper, checks the connected process, waits for device verification and checks that the original request is still valid before activation. Sensor-only access stays separate.
3. The [engine](../crates/control/src/engine.rs) serializes edits against confirmed state. It owns active rule matching, shortcut registration, automatic overrides and the resume request. AutoPilot can send a target, threshold and priority, aggregate GPU load and video activity, and the optional keyboard timeout request. Executable names, match indices, VRAM, CPU distribution and discharge trends stay in the user session. Profile preview, user input, charts and the overlay remain in the dashboard.
4. The helper owns hardware validation, thermal and power decisions, recovery and writes. The host can process events without a Slint timer. A separate writer keeps dashboard I/O off the tray and control loops. The engine receives no recurring requests while idle apart from broker events, optional game detection and requested telemetry.
5. To park a live session, the dashboard completes teardown and sends a final `DETACH` frame with a bounded chart checkpoint. The pipe reader checks the message, EOF and the actual child exit status. Only a clean `PARKED` exit retains the session. A window message only wakes the host to read its private completion channel. Unexpected disconnects revoke approval and leave cleanup to the helper.
6. The [resident route](../crates/app/src/host/resident.rs) drops the old writer and discards display traffic while parked. A nonblocking park hint suppresses construction of display-only activity, panel, match and history updates. If the queue is full, the route still discards them. The hint never gates control, approval, warnings or errors.
7. Resume clears the chart checkpoint and reaches the helper even without a window. A replacement dashboard receives recent charts and one engine snapshot after queued replies drain. It restores the active rules, match, shortcut status and pending state locally, then requests fresh readings. An expired activity snapshot clears the deduplication baseline so the next identical sample reaches the UI. A terminal error replaces the snapshot. No automatic reapproval occurs.

8. The [tray menu](../crates/app/src/tray/menu.rs) uses build-time alpha masks and temporary native bitmaps. While attached it reuses confirmed samples under four seconds old. When parked the popup opens with placeholders and disabled presets. A single asynchronous `peek` response supplies readings and eligible presets. A private channel carries the reply and a window message signals readiness. Reopening the menu joins an outstanding read. Closing it drops the receiver. The worker still forwards any accompanying state changes. A preset can only originate from a menu result, with a second capability and state check in the worker.

Run `cargo test --locked -p rimepilot-control` for the headless fixtures. On PT515-51, [test-reattach.ps1](../scripts/test-reattach.ps1) exercises the real dashboard and Quick panel against synthetic replies under an isolated preferences directory. It rejects any outgoing request beyond sampling. The [workspace check](../scripts/test-workspace.ps1) rejects graphics dependencies in the control and service packages. Building and testing do not install a service.

The [decision history](../crates/control/src/decisions.rs) belongs to the resident AutoPilot session. It stores eight elapsed times and reason codes. A transition updates the dashboard and a single snapshot restores the list after reattachment. A separate instance in the renderer serves Preview. No timers or disk writes are involved. The Slint timing hints and the service use the same [priority windows](../crates/hardware/src/profiles.rs).

The panel worker reads [Windows brightness levels](https://learn.microsoft.com/en-us/windows/win32/wmicoreprov/wmimonitorbrightness), uses [WmiSetBrightness](https://learn.microsoft.com/en-us/windows/win32/wmicoreprov/wmisetbrightness-method-in-class-wmimonitorbrightnessmethods) on a matching instance and tests display modes with [ChangeDisplaySettingsExW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-changedisplaysettingsexw) before requesting a dynamic change. It never sets the registry update flag.

## Building and testing

Use Windows x64, PowerShell 7.2+, Rust MSVC 1.95+, Visual Studio C++ Build Tools, a Windows SDK and the x64 MSVC runtime. The first build fetches the Skia binaries. Run from the repository root.

```powershell
cargo build --release --locked
.\target\release\RimePilot.exe --inspect
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --locked --profile test --all-targets -- -D warnings
.\scripts\test-workspace.ps1
```

For the packaged configuration use `.\scripts\build.ps1 -Test -Lint`. It builds into `target/native/release` and checks the dependency tree, font embedding, manifest and benchmark fixtures. Add `-Desktop` on an interactive Windows desktop with OpenGL and enough space for a 1060 × 700 logical window. It opens isolated test windows and checks the tray, shortcuts, HUD, input, window placement and simulated resume. Set `-BuildFolder` consistently across build, benchmark and packaging scripts for an isolated release.

### Keeping builds small

Reuse the same build folder across runs. For one-off validation set `$env:CARGO_INCREMENTAL = '0'` before the build to avoid retaining incremental compiler data. Keep the two tested executables for a comparison in separate folders. Finish packaging before clearing intermediate files because WiX needs the generated icon and Skia notices.

For the default packaged build, with no custom Cargo build directory set, `cargo clean --target-dir target/native --dry-run` previews the cleanup. Review the paths and remove `--dry-run` only when finished with those binaries. Avoid cleaning the whole repository's `target` if it also contains local tools, reports or offline dependencies.

## Measuring app usage

Follow the [measurement procedure](performance-validation.md#repeat-the-automated-checks). Keep power, scaling, motion, display refresh rate and renderer fixed. The benchmark host skips saved preferences and hardware approval. For [paired comparisons](performance-validation.md#phase-108-performance-and-stability), use the same two release folders for resource counters and motion replay.

## Hardware changes

Read the [model checklist](device-support.md#bring-up-checklist), [session boundary](process-boundary.md) and [recovery procedure](safe-recovery.md). Keep write access gated by exact identity, verified layout and explicit approval. Run fault tests against the mock backend. The [research examples](../crates/hardware/examples) include real hardware writes. Never run them as build or CI steps.

## Making a release

1. Set the version in the root Cargo.toml, refresh Cargo.lock and update the README, installation links and changelog. Add a matching file under `docs/releases/vX.Y.Z.md`. Tag builds check both download URLs against the package version. Development branches check the published version linked from the README.
2. Run the native build and interactive checks. Review the [field checks](performance-validation.md#field-tests-still-pending) separately.
3. Run `.\packaging\build.ps1` then `.\packaging\test.ps1`. The latter verifies checksums, extracts the MSI without installing it and compares shared files to the ZIP and validates the MSI-only service and installer tables. A signing certificate and HTTPS timestamp URL are optional build parameters.
4. Review the exact files and hashes in `dist`. To preserve another build, use `-BuildFolder NAME -Candidate` on both packaging commands. This places the same package types under `target/NAME/packages`. The manual Windows packaging workflow only builds artifacts. Publish a new tag against the tested commit and verify the public downloads. Preserve previously published versions.
