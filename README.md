<div align="center">

<img src="assets/icons/Wing.svg" width="88" alt="">

# RimePilot

**A native Windows dashboard for gaming laptops**

Watch frame times while you play, trace a temperature spike and see how your battery is aging.<br>
Tune cooling, performance and keyboard lighting on the Predator Triton 500 PT515-51.

**Windows 10 & 11 x64**　·　Rust + Slint　·　English / [فارسی](#فارسی)　·　[What's new in 0.3.5](https://github.com/Sir-Adnan/RimePilot/releases/tag/v0.3.5)

[**↓ Download for Windows**](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.5/RimePilot-0.3.5-x64.msi)　　[**↓ Portable ZIP**](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.5/RimePilot-0.3.5-x64.zip)　　[Check laptop support](#supported-laptops)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/slint-smooth.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/images/slint-overview.png">
  <img src="docs/images/slint-smooth.png" width="100%" alt="RimePilot in monitoring mode with CPU and memory history, GPU temperature and a fully charged battery">
</picture>

[Amber](docs/images/slint-smooth.png)　·　[Pearl](docs/images/slint-overview.png)　·　[Quick panel](docs/images/slint-quick.png)　·　[Persian dashboard](docs/images/slint-overview-fa.png)

</div>

## One controller, two ways to run

| Full setup · recommended | Portable ZIP |
| :--- | :--- |
| Install once, then start control without another UAC prompt on the installing account. Choose Auto or **Last on AC** for [smart startup](docs/windows-service.md#at-windows-sign-in). | Extract the whole folder and open normally. Approve the hardware helper per session. Keep `RimePilot.portable` beside the app. |
| Includes an on-demand Windows service and a desktop shortcut by default. | No installed service. The same verified hardware controls are available on supported devices. |

**Upgrading?** End control and exit from the tray. Install over 0.3.4 or [remove an older per-user or same-version test build first](docs/installation.md#upgrading-to-035).

## Get started

1. **Install or unpack.** The 0.3.5 packages are unsigned. [Verify the SHA-256 checksum](docs/installation.md#install), then run the MSI or extract the ZIP and open `RimePilot.exe`.
2. **Choose your start.** Pick monitoring, Default or your saved profile. Open **System** to review compatibility. Check the detected model, available sensors and controls. CPU load, memory and battery readings come from Windows.
3. **Explore a spike.** In **Overview → Analyze**, scroll from five minutes down to twelve seconds. Click to pin a reading and step through nearby samples with <kbd>←</kbd> <kbd>→</kbd>.

## From launch to the last frame

| [AutoPilot · Live View](docs/gaming.md#live-view) | [Live analysis](docs/native.md#smooth-interactions) |
| :--- | :--- |
| [![AutoPilot with simulated CPU and GPU readings and a history of power decisions](docs/images/autopilot-en.png)](docs/images/autopilot-en.png) | [![A pinned CPU and RAM sample with averages for both halves of the chart](docs/images/slint-analysis.png)](docs/images/slint-analysis.png) |
| Why did the fans speed up in Eco? **Live View** shows power decisions and cooling side by side. Try **Performance → Preview**, then enable **AutoPilot** on Overview for this session. The example uses simulated readings. | Did memory use rise after launch? In this example, **Compare halves** shows average RAM usage rising from 64% to 72% while CPU load falls from 20% to 17%. Pin a point to see both readings at that instant. |

**During play**, the [gaming overlay](docs/gaming.md#gaming-overlay) puts FPS and frame time in a corner. Switch to **Detailed** for a 32-sample frame-time graph, CPU load, memory and available temperatures. When a detected game covers the dashboard, decorative animations pause while sampling continues.

**After the match**, look for stutters that average FPS can hide. Check the [session summary](docs/gaming.md#reading-a-session) for P99 frame time and intervals over 33.3 ms. Copy the last 60 foreground samples as CSV for a closer look.

> [!NOTE]
> Frame tracking measures how often supported DXGI and Direct3D 9 games submit frames. Windows may ask for permission. Use a windowed or borderless game for the overlay. Testing with live games is still pending.

## Cooling, lighting and battery care

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/cooling-fa.png">
  <img src="docs/images/cooling-en.png" width="100%" alt="CPU and GPU cooling cards in Smooth with simulated readings">
</picture>

*Smooth preview with simulated readings.* Fan, performance and lighting controls require a compatible [PT515-51](#supported-laptops). Battery insights use data reported by Windows.

| Tool | What you can do |
| :--- | :--- |
| 🌀 **[Cooling](docs/user-guide.md#how-the-fan-curves-behave)** | Edit the Balanced and Eco curves. Each fan group follows its own chip’s temperature. **Smart Cooling** responds faster to heat spikes. **Auto** returns control to firmware. |
| ⚡ **[Performance](docs/user-guide.md#modes-in-detail)** | Choose Eco for lighter work, Balanced for everyday use or Turbo on eligible AC power. Optional [global shortcuts](docs/gaming.md#global-shortcuts) let you switch without leaving a game. |
| 🎨 **[RGB Studio](docs/gaming.md#rgb-studio)** | Pick colors for four keyboard zones or blend a gradient across the keys. Preview the palette before applying it to supported zones. |
| 🔋 **[Smart Battery Care](docs/battery-care.md)** | Track 30 days of health estimates and set a tray reminder at **60%, 80% or 90%**. Follow power draw, time left and discharge trends. |

## Make it yours

Start with **Everyday**, **Gaming** or **Battery** in [Dashboard layout](docs/user-guide.md#personalize-the-dashboard). Drag cards into place, give charts more room with compact spacing or pin the Quick panel above other windows.

[Theme Studio](docs/native.md#personalize-the-dashboard) includes seven palettes, two custom accents and three gallery slots. New installs open in **Pearl** with **Smooth** motion. Choose **Standard** or **Lite** for lighter rendering.

> [!TIP]
> **Try Afterglow** · Pair apricot and violet with OLED black and the Gaming font. In **Settings → Theme Studio**, paste this code and choose **Import** to preview it.
>
> ```text
> RP1-5-1-FFB36B-C4A1FF-3-0
> ```

<details>
<summary><strong>Explore the interface · Cooling, lighting and customization</strong></summary>

| [Fan layout](docs/device-support.md#fan-layout) | [RGB Studio · فارسی](docs/gaming.md#rgb-studio) |
| :---: | :---: |
| [![CPU and GPU fan groups on the cooling map](docs/images/slint-fan-layout.png)](docs/images/slint-fan-layout.png) | [![Four-zone keyboard preview with the Dusk palette in Persian](docs/images/slint-rgb-fa.png)](docs/images/slint-rgb-fa.png) |

[Dashboard layout](docs/images/slint-layout.png) · [Theme Studio](docs/images/slint-theme-fa.png) · [Game monitor](docs/images/slint-monitor.png) · [Device compatibility](docs/images/slint-device.png)

</details>

<details>
<summary><strong>Keyboard shortcuts and tray controls</strong></summary>

| In the dashboard | Action |
| --- | --- |
| <kbd>Ctrl</kbd> + <kbd>K</kbd> | Search commands in English or Persian. Try `FPS`, `theme` or `باتری`. |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>M</kbd> | Toggle the Quick panel. Press <kbd>Esc</kbd> to return. |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>H</kbd> | Hide the dashboard in the system tray. |

Choose **Close to tray** or **Start at sign-in** in Settings. Right-click the [tray icon](docs/native.md#tray-menu) for temperatures, fan speeds and preset shortcuts during control. On the PT515-51, the optional [PredatorSense key](docs/predatorsense-button.md) brings RimePilot forward or hides it again.

</details>

## Supported laptops

RimePilot recognizes [39 Acer and ASUS models](docs/device-support.md#model-catalog). Open **System → Hardware** to see which features your laptop and drivers expose.

| Laptop | Support in 0.3.5 |
| :--- | :--- |
| **Acer Predator Triton 500 PT515-51** | The only model eligible for fan control, performance modes, automatic profile changes and keyboard lighting. **Read sensors** opens a separate read-only session. |
| **Other Acer Predator, Helios and Nitro** | Windows monitoring and feature discovery where available. Select models qualify for a separate [80% charge limit check](docs/battery-care.md#firmware-limit). |
| **ASUS ROG and TUF** | Windows monitoring and ASUS System Control Interface driver status. |
| **Other Windows laptops** | CPU, memory, power and battery data where Windows provides them. |

> [!IMPORTANT]
> Hardware changes are experimental. Close other control utilities before choosing **Enable full control**. Manual activation can apply saved settings. **End control** returns to monitoring. After an interruption, [Safe Recovery](docs/safe-recovery.md) can attempt cleanup at the next approved connection.

**Missing your model?** Open **System → Review report**, remove personal details and [share a laptop report](https://github.com/Sir-Adnan/RimePilot/issues/new?template=laptop-report.md).

## فارسی

<details>
<summary><strong>نمای فارسی و راهنمای شروع رایم‌پایلوت</strong></summary>

<p dir="rtl">برای فعال کردن رابط راست‌به‌چپ، از نوار بالای برنامه «فارسی» را انتخاب کنید. در بخش «سیستم» مدل لپ‌تاپ و امکانات در دسترس را ببینید. برای پایش مصرف پردازنده، حافظه و وضعیت باتری نیازی به اجرای برنامه با دسترسی مدیر ندارید.</p>

<p dir="rtl">در «نمای کلی»، روی «تحلیل» بزنید و با چرخ ماوس بازهٔ زمانی نمودار را تغییر دهید. با کلیک روی یک نقطه، مقدارها ثابت می‌مانند تا بتوانید آن لحظه را دقیق‌تر بررسی کنید.</p>

[![نمای راست‌به‌چپ داشبورد رایم‌پایلوت](docs/images/slint-overview-fa.png)](docs/images/slint-overview-fa.png)

<p dir="rtl">در «عملکرد» ابتدا پیش‌نمایش اتوپایلوت را امتحان کنید. برای فعال‌سازی در نشست جاری، کلید اتوپایلوت را در «نمای کلی» روشن کنید. «نمای زنده» دلیل تغییر توان و واکنش فن‌ها را جداگانه نشان می‌دهد. اجرای خودکار هنگام ورود به ویندوز تنظیم جداگانه‌ای دارد. در نسخهٔ قابل‌حمل هر بار شروع کنترل به تأیید ویندوز نیاز دارد. در نسخهٔ ۰٫۳٫۵، کنترل فن، حالت‌های عملکرد و نورپردازی فقط برای مدل <code>PT515-51</code> در نظر گرفته شده‌اند. تغییر تنظیمات سخت‌افزار هنوز آزمایشی است.</p>

</details>

## Guides and development

[User guide](docs/user-guide.md) · [Installation](docs/installation.md) · [Developer guide](docs/developer-guide.md) · [Performance tests](docs/performance-validation.md) · [Changelog](CHANGELOG.md)

<details>
<summary><strong>Build from source</strong></summary>

Install the [Windows build prerequisites](docs/developer-guide.md#building-and-testing), then run these commands from the repository root. Inspection mode keeps hardware controls locked.

```powershell
cargo build --release --locked
.\target\release\RimePilot.exe --inspect
```

</details>

Built on [Rusty Predator by yavcsd](https://github.com/yavcsd/rusty-predator) under the [MIT license](LICENSE). [Lucide icons](assets/icons/LICENSE.txt) · [Chakra Petch and Ario](assets/fonts/README.md). Independent of Acer and ASUS.
