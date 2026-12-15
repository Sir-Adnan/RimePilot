<div align="center">

# RimePilot

**Tune your fans. Watch your temperatures. Get back to your game.**

A live Windows dashboard for your laptop, with cooling and performance controls for the Acer Predator Triton 500 PT515-51.

[![Windows CI](https://github.com/Sir-Adnan/RimePilot/actions/workflows/ci.yml/badge.svg)](https://github.com/Sir-Adnan/RimePilot/actions/workflows/ci.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-65ddff)](LICENSE)

**Windows 10 & 11 x64** · **English / فارسی** · **0.3.1**

[**Download for Windows**](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.1/RimePilot-0.3.1-x64.msi) · [Portable ZIP](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.1/RimePilot-0.3.1-x64.zip) · [Install & verify](docs/installation.md) · [Check your laptop](#supported-laptops) · [Build the app](#building-from-source) · [نمای فارسی](docs/images/slint-overview-fa.png)

![RimePilot native Windows dashboard](docs/images/slint-smooth.png)

</div>

## From a quiet desk to game night

Pick **Eco** for light work, switch to **Balanced** for everyday use, or turn on **Turbo** before a demanding game. Watch the CPU and GPU respond, then tuck the dashboard into the Windows system tray. Your active fan curves keep running in the background.

RimePilot brings cooling, performance and keyboard lighting together in a native Rust and Slint dashboard that works offline. The app opens with standard Windows permissions. You choose when to start a hardware session.

With [Safe Recovery](docs/safe-recovery.md), RimePilot checks all three fan modes when it hands an active cooling profile back to firmware. After an interrupted session, the next approved connection can finish cleanup before you reapply your settings. Physical device validation is still pending.

## Dashboard

| What you want to do | What you get |
| --- | --- |
| Check your laptop at a glance | Watch CPU load, RAM usage and battery level with standard Windows permissions. |
| Find a temperature spike | Explore the last minute or five minutes of CPU and GPU temperatures. Hover for a timestamp and click to pin it. |
| Fine-tune the cooling | Separate CPU and GPU fan groups, CoolBoost, and draggable Balanced and Eco curves with keyboard controls. |
| Keep an eye on a game | A pinnable Quick panel with temperatures, fan speeds and mode switches. |
| Set up a favorite game | Save up to 32 named presets and activate one before you play. You decide when to switch. |
| Match your setup | Preview keyboard effects, adjust supported zones and choose from seven themes with custom accents and optional motion. |
| Make room on your desktop | Drag the built-in header and resize or maximize the window. Choose whether Close and Minimize send it to the tray. |

<details>
<summary><strong>See the Persian interface · نمای فارسی رایم‌پایلوت</strong></summary>

<p dir="rtl">برای استفاده از رابط راست‌به‌چپ، دکمهٔ «فارسی» را در نوار بالای برنامه انتخاب کنید. زبان و ظاهر دلخواه شما برای اجرای بعدی ذخیره می‌شود.</p>

![RimePilot in Persian with simulated temperatures](docs/images/rimepilot-fa.png)

</details>

## Try the demo

Download the [source ZIP](https://github.com/Sir-Adnan/RimePilot/archive/refs/heads/main.zip), extract it and open [`ui/index.html`](ui/index.html) in a browser. Switch modes, adjust a curve and explore the themes. The demo simulates readings and runs without hardware access. Native window and tray actions require the Windows app.

## Supported laptops

RimePilot checks the manufacturer and exact model before offering control. The [monitoring dashboard](docs/images/compatibility.png) shows Windows readings and a local inventory of individual features. Temperature and fan readings depend on verified hardware and Windows access.

![Interactive temperature chart and live system metrics in the simulated dashboard](docs/images/charts.png)

*Simulated data. Use the arrow keys to inspect samples and Escape to clear a selection.*

| Laptop | Current support |
| --- | --- |
| **Acer Predator Triton 500 PT515-51** | The only control profile. Read-only thermals when Acer permits access and sensor checks pass. The helper checks the fan layout and temperature sensors. Individual controls depend on detected features. |
| Other recognized Acer Predator, Helios, Triton and Nitro models | Read-only feature discovery where Acer WMI is available. |
| ASUS ROG / TUF | Windows monitoring and independent System Control Interface inventory. No firmware control. |
| Lenovo Legion / LOQ, HP OMEN / Victus, Alienware | Windows CPU, memory, power and family identification. |
| Other models | Windows monitoring and local identity where available. |

**Want to help bring your laptop to RimePilot?** Run `RimePilot.exe --inspect`, open **System → Review report** and review the model and BIOS fields. [Request support for your model](https://github.com/Sir-Adnan/RimePilot/issues/new?template=laptop-report.md) with a sanitized report. Leave out serial numbers and personal details.

## Native Windows dashboard

![RimePilot in Pearl with live Windows readings and the native profile selector](docs/images/slint-overview.png)

Try the [Rust and Slint build](prototypes/slint/README.md) for a live dashboard with CPU and GPU temperatures, interactive charts, fan curves, keyboard effects and seven palettes. New installations start in English with the Pearl theme and Smooth motion. Hover a profile to preview its animated wave, then pin a chart reading to compare CPU load and memory at the same instant. Start with `--inspect` to explore without enabling hardware control.

**Jump straight to the data.** Press **Ctrl+K** and search in English or Persian. Open **Live analysis** to zoom from five minutes down to twelve seconds, pin a sample and compare CPU and GPU temperature peaks with their 95th percentiles.

**Make the dashboard yours.** Drag CPU, memory and battery cards into place, give charts more room with Compact spacing or start with temperature history. [Theme Studio](prototypes/slint/README.md#personalize-the-dashboard) lets you pair two accents, choose a font, keep three looks in your gallery and share a favorite with a short code. Try the optional Mica background in Windows 11.

**See how your game runs.** Choose a corner for the [gaming overlay](docs/gaming.md#gaming-overlay). Follow CPU and RAM usage, available temperatures and supported games’ frame times. Review slow frames after a match. Give your keyboard a new look with [RGB Studio](docs/gaming.md#rgb-studio).

**Keep an eye on temperatures while you play.** Open the [Quick panel](prototypes/slint/README.md#quick-panel-and-window-settings) from Overview or the tray. Check temperatures, fans and system load in one floating window. Use the pin to keep it on top. Press **Esc** to return to the dashboard. Startup in the tray is optional.

![RimePilot Quick panel](docs/images/slint-quick.png)

**Let your games choose a profile.** Add a game in Performance, preview the match, then opt into Balanced or Eco for the duration of a game. Take over with Ctrl + Shift + F6–F9. Try **Smart Cooling** for faster fan response to heat spikes. [Set up game profiles](docs/gaming.md).

**Pick a color right on the keyboard preview.** Choose a supported zone, drag across the color field or enter a hex value. Apply each change when ready.

Open the dashboard normally. **Enable control → Continue** shows what will change before Windows asks for permission. Only the hardware helper runs as administrator. Open **System** for the [model catalog](docs/device-support.md), battery health, individual feature status and **Review report**. You decide whether to copy and share the report.

Some Acer models restrict sensor access. On the verified PT515-51, start the app normally and choose **Read sensors** to request a read-only session with Windows approval. Unavailable temperatures are labeled and missing fan readings appear as dashes. **Enable control** can restore saved device settings and requires a separate approval.

Keep Smooth and turn on **Minimize to tray** in Quick start to release the monitoring window between sessions. Active control and game tracking keep the renderer resident. For a lighter footprint with the window open, choose Standard or Lite. See the [native performance tests](docs/performance-validation.md) for measurements and limitations.

## Building from source

Use PowerShell 7, Rust MSVC 1.95 or later, Visual Studio C++ Build Tools and a Windows SDK. [Native build details](prototypes/slint/README.md#try-it) include the graphics options and runtime requirements.

```powershell
.\prototypes\slint\build.ps1 -Test -Lint
.\target\slint\release\rimepilot-slint.exe --inspect
```

The root Cargo executable builds the legacy WebView2 interface. The MSI and portable ZIP use Slint. The executable embeds the dashboard, icons and Persian font. English is the default. Select **فارسی** in the header to switch languages.

> [!IMPORTANT]
> The 0.3.1 packages are unsigned. [Compare their SHA-256 digests](docs/installation.md#install) before installing. The new interface and helper have been tested with simulated hardware. Live control still needs physical validation. Run a trusted build normally. Close other fan utilities before selecting **Enable hardware control**. The app checks for a few known tools by process name, so it can miss conflicts. Windows asks for approval to start a separate helper under the same account. That helper can restore previously saved settings and change hardware and power limits.

## Keep it within reach

**Got a Predator Triton 500 PT515-51?** Turn on **Settings → PredatorSense key**, **Close to tray** and **Start at sign-in**. Press the dedicated button to bring RimePilot forward or tuck it away. [Set up the key](docs/predatorsense-button.md) for a cold launch after Exit.

**Settings → Check for updates** looks for a stable GitHub release only when you ask. Review and install the verified MSI yourself.

| Shortcut or action | Result |
| --- | --- |
| `Ctrl + ,` | Open Settings |
| `Ctrl + Shift + M` | Toggle Quick panel |
| `Esc` | Return from Quick panel |
| `Ctrl + Shift + H` | Hide to the system tray |
| Right-click the tray icon → **Exit** | End the session and quit |

These shortcuts work inside the dashboard. In **Settings**, choose what happens when you close or minimize the window. To start in the background, run `RimePilot.exe --hidden`. Hardware stays locked until you enable it.

## For developers

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

See the [development roadmap](docs/roadmap.md) and [how to measure RimePilot’s resource use](docs/developer-guide.md#measuring-app-usage).

Read the [developer guide](docs/developer-guide.md), [device support plan](docs/device-support.md) and [process boundary](docs/process-boundary.md) before adding a model. A successful sensor read alone cannot validate fan control.

[Installation](docs/installation.md) · [User guide and CLI](docs/user-guide.md) · [Settings](docs/settings-file.md) · [Firmware](docs/firmware-interface.md) · [PredatorSense key](docs/predatorsense-button.md)

## Credits and license

RimePilot builds on [Rusty Predator by yavcsd](https://github.com/yavcsd/rusty-predator) under the [MIT license](LICENSE). The interface uses [Lucide icons](ui/icons.js) [Chakra Petch and Ario](prototypes/slint/ui/fonts/README.md) and [Vazirmatn in the classic client](ui/OFL-Vazirmatn.txt). This independent project has no affiliation with Acer, ASUS or other laptop manufacturers.
