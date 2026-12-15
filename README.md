<div align="center">

<img src="assets/icons/Wing.svg" width="72" alt="">

# RimePilot

**See what changes when your game starts.**

Track frame times, temperatures and battery health in one native Windows dashboard.

[**Download 0.3.3 for Windows**](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.3/RimePilot-0.3.3-x64.msi)　·　[Portable ZIP](https://github.com/Sir-Adnan/RimePilot/releases/download/v0.3.3/RimePilot-0.3.3-x64.zip)　·　[Release notes](https://github.com/Sir-Adnan/RimePilot/releases/tag/v0.3.3)

Windows 10 & 11 x64　 ·　 English / [فارسی](docs/images/slint-overview-fa.png)　 ·　 Rust + Slint

![The RimePilot dashboard in Amber with a live CPU chart, GPU readings and battery dial](docs/images/slint-smooth.png)

</div>

### From desktop to game

| | |
| --- | --- |
| **Before you play** | [Preview a profile](docs/gaming.md) for your game. See how power and temperature affect the choice. |
| **In the game** | Keep FPS and frame time in one corner. Expand the overlay to catch spikes and check CPU, memory and temperatures. |
| **After a session** | [Compare two halves of a chart](docs/images/slint-analysis.png), pin a sample or copy the game report as CSV. |
| **On the move** | [Check battery health](docs/battery-care.md), follow capacity over time and set a charge reminder. |

Press **Ctrl + K** to jump to a tool. Choose **Everyday**, **Gaming** or **Battery** in Dashboard layout, then make it yours in Theme Studio.

### Will it work on my laptop?

Start normally. Open **System** to see what your laptop reports. RimePilot [recognizes 25 Acer and ASUS models](docs/device-support.md#model-catalog). Windows monitoring also works on other laptops. Available readings vary.

> [!IMPORTANT]
> Fan, performance and lighting controls are limited to the **Acer Predator Triton 500 PT515-51**. Charge limits have a [separate compatibility list](docs/battery-care.md#firmware-limit). Physical writes remain experimental. Close other control tools before approving access. Packages are unsigned. [Verify the download](docs/installation.md#install).

[User guide](docs/user-guide.md) · [Build from source](docs/developer-guide.md) · [Report a laptop](https://github.com/Sir-Adnan/RimePilot/issues/new?template=laptop-report.md) · [MIT license](LICENSE)

Based on [Rusty Predator by yavcsd](https://github.com/yavcsd/rusty-predator). [Icons](assets/icons/LICENSE.txt) · [Fonts](assets/fonts/README.md). Independent of Acer and ASUS.
