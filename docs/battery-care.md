# Smart Battery Care

Open the **Battery Care** card, select **System → Smart Battery Care** or search for **battery** or **باتری** with **Ctrl + K**. Escape closes the panel.

## What the numbers mean

- **Charge** is the current Windows percentage. **Remaining** is the energy reported by Windows in Wh. If Windows reports more remaining energy than the last full-charge capacity, the panel flags the discrepancy and preserves both readings. It never converts that ratio to a charge percentage.
- **Estimated health** is the current full-charge capacity divided by design capacity, rounded to the nearest percent. **Estimated wear** is the difference from 100%. When full capacity exceeds the design rating, the panel shows the actual ratio and labels it above design. A single reading cannot diagnose a battery fault.
- **Battery power** comes from the signed [Windows battery report](https://learn.microsoft.com/en-us/uwp/api/windows.devices.power.batteryreport.chargerateinmilliwatts). Negative power is shown as discharge, positive as charge. Zero and missing data have different displays. This is the aggregate battery reading, independent of the adapter wattage.
- The panel refreshes the report on opening, on a power transition and every 15 seconds while displayed. System uses a two-minute interval. Refresh requests run off the UI thread. A hidden or game-covered dashboard does not schedule battery reports.
- Switch between charge and health. Hover to inspect a time slot. Click to hold the selection and click again to release. Missing slots remain empty. Charge uses the latest reading per minute from the last hour of the current dashboard process. Daily health uses the first valid reading observed in System or Battery Care each UTC day. Bars fill up to 100%. Read the exact value in the header.
- Up to 30 daily entries live under `%LOCALAPPDATA%\RimePilot\<profile>\battery-health-v1.json`. Uncatalogued models share the `windows` folder for the local account. This is an aggregate history and can span a battery replacement. Exit and remove that file to reset it. Inspection and benchmarks use in-memory data only. Battery readings are excluded from shared compatibility reports.

## Charge reminder

Choose **60%**, **80%**, **90%** or **Off**. The default is off. The tray listens for Windows power events while enabled. It requests a notification once when charge crosses the selected threshold on AC, including when the window is hidden to tray. Selecting a threshold already reached stays silent. The level must fall below it before another alert. Exiting RimePilot stops reminders. Windows notification preferences and quiet time may suppress alerts. The only saved reminder preference is a one-byte selection in `%APPDATA%\RimePilot\battery-reminder-v1`.

**A reminder cannot stop charging.** The USB charging floor in System only affects power to peripherals while the laptop is off.

## Firmware limit

The [Acer charge limit](https://community.acer.com/en/en/kb/articles/19027-battery-charge-limit-function-on-acer-notebooks) is an 80% mode. Restore default disables that mode. The device decides when to charge. Enabling the limit above 80% does not request a forced discharge.

| Product | RimePilot 0.3.3 |
| --- | --- |
| Acer Predator PT515-51, BIOS V1.13 | The local read-only check returned function mask 0 and result 1. No limit control. |
| Acer Nitro AN515-58, Nitro ANV15-51, Predator PHN16-71 | Eligible for a separate battery check on exact product strings. Require a positive device response. Physical Windows writes remain untested. |
| Acer Nitro AN515-57, Nitro AN517-54 | Phase 8.4 adds a status check only. Both the UI and the helper reject changes, even with a positive status read. |
| Other Acer, ASUS and unknown models | Windows monitoring and optional reminders only. |

Candidates follow the [upstream device list](https://kernel.googlesource.com/pub/scm/linux/kernel/git/torvalds/linux/+/4dbe5ea929ac5a5b8dc21787d0e79fc55a0ea9ac/drivers/platform/x86/acer-wmi-battery.c) and [WMI description](https://cdn.kernel.org/doc/html/latest/wmi/devices/acer-wmi-battery.html). This is separate from the gaming controller. No general fan, lighting or power-profile access is granted.

1. Open the normal dashboard and select **Check support**. Approve Windows for a single status read. The check requires the Acer GUID, a supported health bit, valid response fields and inactive calibration.
2. On the two read-only Nitro models, **Check again** is the only follow-up. On eligible models with AC connected, select **Limit to 80%** or **Restore default**, then **Confirm change**. A separate Windows prompt authorizes one operation. Close conflicting control utilities first.
3. The helper rechecks identity and firmware status, skips redundant changes, checks power and known utilities before writing, and reads back the result. A failed or unconfirmed write is never retried automatically. Use **Check** to read the current state again. The firmware may keep its setting across restarts. RimePilot does not reapply a saved limit.
4. For validation on each candidate, record model, BIOS, original state, readback and the actual charging behavior over time. Check cancellation, removal of AC, resume and restoration of the original setting. A positive readback alone cannot establish the physical cutoff. Physical tests require the device owner's approval.
