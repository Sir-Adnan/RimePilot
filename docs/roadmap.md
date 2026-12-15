# RimePilot development plan

## Current release

[0.3.5](releases/v0.3.5.md) brings adaptive power, independent cooling and [AutoPilot Live View](gaming.md#live-view) to the native Windows dashboard. The [changelog](../CHANGELOG.md) tracks earlier versions. The [performance report](performance-validation.md) distinguishes measurements on installed hardware from renderer tests.

## Next validation work

| Priority | Test | Evidence to collect |
| --- | --- | --- |
| 1 · Real games | Repeat the same scene on AC with and without AutoPilot, overlay and a parked dashboard. | [Frame time and resource traces](performance-validation.md#field-tests-still-pending), cooling decisions and session recovery. |
| 2 · Hardware | Test interruption, sleep, resume, charge limits and manual overrides on eligible laptops. | [Recovery matrix](safe-recovery.md#physical-validation-still-required), physical charge cutoff and restoration of [optional display settings](gaming.md#display-and-lighting). |
| 3 · Desktop | Compare Smooth on 144 and 165 Hz displays across mixed DPI and both languages. | Renderer intervals, visible stutter and input response. Log the panel mode separately from renderer throughput. |
| 4 · Devices | Use the [bring-up checklist](device-support.md#bring-up-checklist) for each Acer and ASUS model. | Exact model identity, sensor layout and verified controls. Keep unverified controls disabled. |
| 5 · Distribution | Test upgrade and rollback on a clean Windows installation. | Service identity, retained profiles and sign-in behavior. Sign future builds when a publisher certificate is available. |
