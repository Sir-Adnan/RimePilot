# RimePilot

RimePilot is an independent Windows laptop dashboard derived from [Rusty Predator](https://github.com/yavcsd/rusty-predator). The dashboard runs offline in WebView2. Rust owns hardware access, tray events, rollback and fan scheduling. The project is unaffiliated with Acer and ASUS.

**0.3.0-alpha.1 · Private preview** · Windows 10/11 x64 · English and فارسی

![RimePilot dashboard with simulated data](docs/images/rimepilot-en.png)

[Compatibility screen](docs/images/compatibility.png) · [نمای فارسی](docs/images/rimepilot-fa.png)

## Quick start

- Open [ui/index.html](ui/index.html) in a browser to try the interface with simulated readings and no hardware access. This preview never talks to the Rust application.
- Launch `RimePilot.exe` normally. The dashboard and tray run with standard permissions. An elevated desktop launch is refused. The build is unsigned. Use a trusted copy.
- The compatibility screen shows manufacturer, model, recognized family, firmware version and per-feature checks. **Unchecked** means the app lacks evidence. **Not detected** means a read did not confirm a feature.
- On an exact profile, close other fan utilities first. **Enable hardware control** starts a separate headless instance through UAC. The helper must run under the same account and verifies the model, fan slots and temperature sensors before restoring existing settings. Cancelling keeps the dashboard locked. Closing the window hides it to the tray. Choose **Exit** to end the session.
- `--inspect` always opens the read-only window, without an enable button. `--identify` emits the device JSON without contacting vendor firmware. Review all reports before sharing.
- The dashboard requires Microsoft Edge WebView2 Runtime. If initialization fails, a supported machine falls back to the original English Win32 controls. `--classic` also selects that UI when starting a fresh instance.
- English is the default. Use **فارسی** in the header to switch to Persian. A saved selection takes precedence. Appearance, motion and named game presets are stored separately from hardware preferences.

## Supported laptops

| Hardware | Current behavior |
|---|---|
| Acer Predator Triton 500 PT515-51 | Original Acer WMI adapter and duty calibration. Features are individually probed. New UI tested with mock firmware. |
| Other identified Acer Predator, Helios, Triton and Nitro devices | Read-only discovery where Acer WMI is available. No automatic settings restore or vendor writes. |
| ASUS ROG / TUF, Lenovo Legion / LOQ, HP OMEN / Victus and Alienware | Vendor and series hints from Windows. No vendor control or telemetry. |
| Other or incomplete identities | Windows system identification and local report only. |

A readable firmware value does not establish that writes use the same encoding. Do not enable control by broadening a family match. See [Device support](docs/device-support.md) and the [process boundary](docs/process-boundary.md).

## Dashboard

- Overview shows CPU, GPU, system temperature, RPM, duty and five minutes of in-memory temperature history. Sensor polling stops when hidden or minimized. Active fan curves continue.
- Cooling provides separate CPU and GPU groups, CoolBoost and a draggable Balanced/Eco curve editor. Arrow keys move a focused point. Changes to the curve require Save. The last point must reach 100% by 95 °C.
- Performance contains GPU settings and up to 32 game names with manually activated performance modes. No executable scanning, game launching or automatic overclocking.
- Lighting previews the keyboard effects and shows detected zones. The diagram is illustrative. The actual keyboard effect cannot be read back.
- System shows available firmware controls and the local support report. Settings includes six themes, accent color, mode colors, motion and language.
- The compact button or **Quick panel** in the tray opens an always-on-top view. Background curves and hotkeys remain native.

## Building from source

Use the stable Rust MSVC toolchain and Visual Studio C++ build tools with a Windows SDK. Run from the repository root.

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Output is `target\release\RimePilot.exe`. Assets are embedded at compile time. Node is only needed for the optional browser tests. For a local WebView2 smoke test with mock hardware, run `cargo test --lib embedded_dashboard -- --ignored`.

Additional switches are `--hidden`, `--toggle` and `--status FILE`. The status command writes a local report. Check it before sharing. The legacy settings directory, mutex, registry key and Rust library name are retained for compatibility. If a Rusty Predator instance is running, close it from its tray before starting RimePilot.

## Guides

[Installation](docs/installation.md) · [Controls and modes](docs/user-guide.md) · [Settings](docs/settings-file.md) · [Device support and roadmap](docs/device-support.md) · [Developer guide](docs/developer-guide.md) · [Firmware](docs/firmware-interface.md) · [Hardware key](docs/predatorsense-button.md)

## License

[MIT](LICENSE). The embedded Lucide icon subset carries its license in [icons.js](ui/icons.js). The Persian font is Vazirmatn under the [SIL Open Font License](ui/OFL-Vazirmatn.txt). The license is also embedded with the font.
