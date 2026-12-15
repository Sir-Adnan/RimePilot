# Developing RimePilot

## Code layout

Use the root Cargo workspace and lockfile. The binary target is `RimePilot`. All six packages share the workspace version. The UI and helpers are roles of one executable.

| Package | Responsibility |
| --- | --- |
| [app](../crates/app/src/main.rs) | Slint window, tray host, pages, charts, interactive editors, overlay, diagnostics and updates |
| [core](../crates/core/src/lib.rs) | Protocol encodings, sensor math and fan curves. No Windows or UI dependencies |
| [hardware](../crates/hardware/src/lib.rs) | Model catalog, inspection, WMI, controller, profile storage and recovery |
| [broker](../crates/broker/src/lib.rs) | Windows approval, local pipe transport, session client and timeouts |
| [monitoring](../crates/monitoring/src/lib.rs) | CPU, memory, power and battery samples without a graphics dependency |
| [gaming](../crates/gaming/src/lib.rs) | Frame timing capture, ETW worker and frame helper |

[Dashboard](../ui/dashboard.slint) imports shared components, pages, animations and themes. [Build resources](../crates/app/build.rs) embed the Slint files, fonts, application icon, version and standard-user manifest. Keep the notices with the [fonts](../assets/fonts/README.md) and [icons](../assets/icons/LICENSE.txt).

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

Follow the [measurement procedure](performance-validation.md#repeat-the-automated-checks). Keep power, scaling, motion, display refresh rate and renderer fixed. The benchmark host skips saved preferences and hardware approval.

## Hardware changes

Read the [model checklist](device-support.md#bring-up-checklist), [session boundary](process-boundary.md) and [recovery procedure](safe-recovery.md). Keep write access gated by exact identity, verified layout and explicit approval. Run fault tests against the mock backend. The [research examples](../crates/hardware/examples) include real hardware writes. Never run them as build or CI steps.

## Making a release

1. Set the version in the root Cargo.toml, refresh Cargo.lock and update the README, installation links and changelog. Add a matching file under `docs/releases/vX.Y.Z.md`. The workspace check validates both download URLs against the package version.
2. Run the native build and interactive checks. Review the [field checks](performance-validation.md#field-tests-still-pending) separately.
3. Run `.\packaging\build.ps1` then `.\packaging\test.ps1`. The latter verifies checksums, extracts the MSI without installing it and compares its payload to the ZIP. A signing certificate and HTTPS timestamp URL are optional build parameters.
4. Review the exact files and hashes in `dist`. The manual Windows packaging workflow only builds artifacts. Publish a new tag against the tested commit and verify the public downloads. Preserve previously published versions.
