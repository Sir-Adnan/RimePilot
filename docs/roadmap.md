# RimePilot development plan

## Current release

Version 0.3.2 consolidates the Rust and Slint desktop into [one workspace](developer-guide.md#code-layout). Standard-user monitoring, explicit control, the gaming overlay and personalization share the same installer and portable application. See [release history](../CHANGELOG.md) for previous milestones.

## Next priorities

| Area | Evidence required |
| --- | --- |
| Hardware validation | Verify [Safe Recovery](safe-recovery.md) on a PT515-51, including cancelled approval, sensor failure, disconnect, resume and return to firmware. |
| Battery health | Compare Windows capacities with a real device. Keep charge limits disabled without a validated model-specific interface. |
| Smart profiles | Check game detection, manual overrides, power transitions and frame capture in actual games. |
| Device support | Use the [bring-up checklist](device-support.md#bring-up-checklist) for each Acer and ASUS model. Preserve read-only access until individually validated. |
| Desktop quality | Review bilingual layout, mixed DPI, motion at 144 and 165 Hz, and the [benchmark matrix](performance-validation.md). |
| Distribution | Verify a real upgrade and rollback on a clean Windows installation. Sign future builds when a publisher certificate is available. |
