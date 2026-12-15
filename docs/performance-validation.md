# Native performance validation

See the [roadmap](roadmap.md) for remaining field work. The renderer checks below are isolated from hardware control. The [installed session](#installed-pt515-51-session) used the previous 0.3.5 candidate and the same service binary.

## Phase 10.10 Fan rendering

The 0.3.5 release uses FemtoVG to rotate one shared blade image. The comparison build adds the same diagnostic switch to the prior renderer. In both builds, `-Fans` overrides only the two Overview illustrations and RPM labels (2460 / 3480 RPM, 41 / 58% duty). The window labels this input as simulated. No game, hardware session or fan edit is involved.

```powershell
./scripts/test-motion.ps1 -BuildFolder phase1010 -Natural -RequireGpuWave -Seconds 10 -Fans
./scripts/test-motion.ps1 -BuildFolder phase1010 -Natural -RequireGpuWave -Seconds 10
./scripts/test-tray.ps1 -BuildFolder phase1010 -Cycles 12
```

Use your own release folder name. Keep the pointer outside the window. The fan test measures the isolated dashboard after four seconds of warmup. Frame intervals span the renderer probe, including startup. GPU is the busiest measured engine, CPU is normalized across logical processors and private working set excludes GPU memory. Throughput is renderer submissions per second, not a game's FPS or a guarantee of displayed frames.

Dashboard SHA-256 values

- Reference with probe — `71AB96FC775E357FB29F527C1EC3FC2C7669B4B7C76ED449B44CD74E24923736`
- Release — `30EBC2FDD14E41CB75AB211DDA950D364EA2B3DCF1F38B6A4A6160558E2AB1BA`

Three short AC runs per build, Pearl and Smooth, with no compiler running during the measured intervals. Order was reference, release, release, reference, reference, release. Values are simple means of the per-run statistics, except for the private memory range.

| Dashboard | CPU | Busiest GPU engine | Private MiB | Submissions/s | Median render stage | P99 interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reference | 3.815% | 6.634% | 64.39–64.76 | 143.00 | 2.163 ms | 11.668 ms |
| 0.3.5 | 2.937% | 8.603% | 48.15–64.05 | 143.25 | 1.380 ms | 11.859 ms |

CPU fell by about 23% while the busiest GPU engine rose by 1.97 percentage points. The shorter render stage did not improve P99 frame intervals consistently. One low memory sample makes the private working set inconclusive. A separate 10-second natural run without the RPM fixture logged 326 intervals including entry animation and deliberate idle gaps. No energy, game performance or 165 Hz result is implied.

Across 12 isolated parking cycles the host ended with the same handle count, +0.082 MiB private working set and +0.152 MiB committed memory. These cycles overlapped compilation. They exercise lifecycle behavior and cannot rule out a long-term leak. Reattachment, Quick panel, window placement and simulated resume passed. The final MSI and portable ZIP were extracted and compared against the release executables without replacing the installed candidate.

## Phase 10.9 Local candidate

Use the phase 10.8 development binary for the immediate comparison. Keep the pointer away from both windows. A quiet dashboard intentionally skips frames. Count submissions in the natural run, then compare frame intervals separately with the same pointer replay.

```powershell
foreach ($build in 'phase108','phase109') {
    ./scripts/test-motion.ps1 -BuildFolder $build -Seconds 12 -RequireGpuWave -Natural
}
./scripts/compare-resources.ps1 -Baseline phase108 -Candidate phase109 -States Open -Rounds 2 -Seconds 14 -Raw
./scripts/compare-motion.ps1 -Baseline phase108 -Candidate phase109 -Replay -Blocks 1 -Seconds 6
./scripts/test-tray.ps1 -BuildFolder phase109 -Cycles 24
```

The two chart layouts now use one distance-based transition. Unattended advances take 125–420 ms. Hover retains a 480 ms glide, and inspecting a sample disables movement under the pointer. Chart history keeps eight-byte clock labels inline. Only the selected label needs a Slint string. While fully covered by a matched game, the HUD and preview reuse CPU and RAM readings without formatting a memory caption or reading power for that caption. The controller keeps its own power checks.

### Monitoring and Smooth motion

On AC, two 14-second open dashboard runs per build used the same Windows system and FemtoVG renderer. The local candidate dashboard SHA-256 was `D6DF65494EB6D0D47AAA4300AACDCBDA2FB5E4D1F8244A348744B95D2255EAC4`.

| Open dashboard | CPU | Busiest GPU engine | Mean private memory | Peak commit |
| --- | ---: | ---: | ---: | ---: |
| 10.8 | 0.842% | 1.832% | 66.66 MiB | 130.80 MiB |
| 10.9 | 0.659% | 1.362% | 66.58 MiB | 131.07 MiB |

The quiet 12-second probe counted 576 frame intervals in 10.8 and 380 in 10.9. Intentional idle gaps are included. In a separate six-second pointer replay with two runs per build, mean renderer throughput was 143.30 and 143.54 frames/s respectively. Mean P99 intervals were 11.688 and 10.949 ms. These are short monitoring-only checks on a single machine. Moving fans and real games need separate measurements.

Across 24 isolated open, minimize, restore and park cycles, the first and last parked host samples both showed 169 handles and 1.953 MiB private working set. Committed private memory changed by −0.043 MiB. The cycle test overlapped compilation and does not rule out long-term leaks.

### Upgrade check

On the PT515-51, the local unsigned MSI upgraded the machine-wide 0.3.4 installation under the original account. Windows Installer returned 0. One 0.3.5 product entry remained. Both installed binaries matched their candidate hashes. The verification script confirmed the owner, demand start, required privileges and standard-user access. The service remained stopped before activation. Both shortcuts, all eleven saved preference files and the Auto on AC registration were preserved. The check did not include a new sign-in or a downgrade.

### Live AutoPilot measurements

Use [measure-session.ps1](../scripts/measure-session.ps1) only after the operator starts the installed app and approves control. Check the selected mode visually. Measure the open and parked states separately with the same power source and no compiler running. Reopening the dashboard changes the process group. The sampler rejects process replacement, CPU counter resets and power-source changes. CPU is normalized to the logical processor count for each process. Private memory excludes graphics allocations.

```powershell
./scripts/measure-session.ps1 -IncludeService -Seconds 30 -Raw
./scripts/measure-session.ps1 -IncludeService -Seconds 120 -GameProcessId 1234 -Raw
```

Use the second command with the PID of a game already running. It checks the lifetime of that process without including it in RimePilot's totals. It cannot verify focus, scene content, frame rate or AutoPilot state. Do not infer gaming costs from synthetic cover or monitoring-only numbers.

### Installed PT515-51 session

The operator confirmed **Control active** and **AutoPilot** without another UAC prompt after the upgrade. Windows reported AC. The dashboard used Smooth, Pearl and a five-minute history. The first observation mixed window states and was discarded. The same host and service processes continued across the following observations. On both returns a new responsive dashboard received the reattach flag. Process counters cannot confirm the exact decision shown by AutoPilot or actual fan duty.

| Window state | Seconds | Group CPU | Service CPU | Mean private MiB | Peak commit MiB | Handle change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Tray | 45.35 | 0.011% | 0.011% | 4.00 | 5.44 | +2 |
| Overview | 35.75 | 3.660% | 0.004% | 67.89 | 124.66 | −6 |
| Overview | 25.30 | 3.514% | 0.005% | 68.36 | 125.75 | −6 |
| Tray | 100.59 | 0.003% | 0.001% | 4.13 | 5.55 | +4 |

In the open samples, the dashboard alone accounted for 3.657% and 3.504% CPU. Busiest GPU engine use was 6.357% and 6.379%. GPU counters were absent while parked. The first and second tray intervals ended with 396 and 390 handles, respectively. Neither showed sustained growth in private commit. Repeat over hours and under a real game before drawing conclusions about memory leaks or gameplay. Profile rotating fan rendering separately from service CPU.

## Phase 10.8 Performance and stability

The [paired check](../scripts/compare-resources.ps1) launches isolated Smooth inspection sessions in alternating order per state. Use different executable hashes, the same power source and no background builds. It reports the mean of the per-run CPU, busiest GPU engine and private working set values. If a GPU counter is missing in any run, that group's GPU value stays blank. Peak commit and maximum handle change use the largest value across runs. Keep the full JSON to inspect individual measurements.

```powershell
$r = ./scripts/compare-resources.ps1 -Baseline phase99 -Candidate phase108 -Seconds 8 -Rounds 2 -Raw
$r | ConvertTo-Json -Depth 10 | Set-Content target/perf108-resource.json
./scripts/compare-resources.ps1 -Baseline phase99 -Candidate phase108 -States Open,Covered -Seconds 20 -Rounds 1 -Raw
$m = ./scripts/compare-motion.ps1 -Baseline phase99 -Candidate phase108 -Seconds 6 -Replay -Blocks 1
$m | ConvertTo-Json -Depth 10 | Set-Content target/perf108-motion.json
./scripts/test-tray.ps1 -BuildFolder phase108 -Cycles 12
./scripts/test-reattach.ps1 -BuildFolder phase108
cargo test --locked -p rimepilot-control parked_activity_stress
cargo test --locked -p rimepilot-hardware extended_trace
```

### Paired measurements

Windows 10.0.26300 reported AC and 12 logical processors. Both builds used FemtoVG and Smooth. The binaries identify as 0.3.4, so use SHA-256 to distinguish the release baseline (`CAD1310D153F0999C69424AB887C87378A3ECF7A9DEB4BF65F9474332D53C513`) from the development build (`72204C72A7F9AC2A76BD0CE24CF3E524917A81D519AD00AFE8E4C9116A7525F0`).

| Two 8 s runs per build | CPU % | Busiest GPU engine % | Mean private MiB | Peak commit MiB |
| --- | ---: | ---: | ---: | ---: |
| Tray · 0.3.4 | 0 | unavailable | 1.87 | 2.59 |
| Tray · 10.8 | 0 | unavailable | 1.90 | 2.61 |
| Open · 0.3.4 | 0.886 | 2.000 | 66.66 | 130.57 |
| Open · 10.8 | 0.982 | 2.094 | 66.62 | 130.72 |
| Simulated cover · 0.3.4 | 0.667 | 1.380 | 65.96 | 131.88 |
| Simulated cover · 10.8 | 0.016 | 0 | 66.03 | 129.96 |

The baseline covered runs differed markedly at 0 and 1.334% CPU. The two open ranges overlap. Zero values can reflect counter resolution. These measurements exclude AutoPilot, the service and actual games.

One additional 20-second pass per build recorded 0.872% CPU, 1.659% GPU and 66.32 MiB private working set for the open baseline and 1.021% CPU, 1.549% GPU and 66.22 MiB for the open candidate. Under simulated cover, the respective CPU readings were 0.019% and 0.037%, GPU counters both read zero and private working sets were 65.45 and 65.34 MiB. These short runs do not demonstrate lower overall CPU use. Profile the open dashboard separately from active automation before release.

| Smooth interaction replay | Mean renderer frames/s | Mean P95 ms | Mean P99 ms | Long intervals |
| --- | ---: | ---: | ---: | ---: |
| 0.3.4 | 140.62 | 9.118 | 14.260 | 2.835% |
| 10.8 | 141.78 | 8.908 | 12.444 | 2.405% |

One counterbalanced block used two six-second replay runs per build with the GL wave. The probe measures renderer callbacks during simulated pointer movement. It cannot establish game FPS or guarantee smooth presentation on other displays.

### Session lifetime and activity

Twelve isolated open, minimize, restore and park cycles left the host at 164 handles, 1.949 MiB private working set and 2.648 MiB private commit at both endpoints. The separate simulated reattachment check restored chart history in the dashboard and Persian Quick panel. These short runs overlap compilation, so launch latency is excluded. Repeat over longer sessions before drawing conclusions about leaks.

The engine fixture cycles through 100 attachments with 1,000 changing VRAM values per parked interval. It checks delivery to the simulated controller separately from dashboard traffic. A second fixture covers expired data followed by an identical fresh reading. The policy trace exercises each priority over 50,000 two-second ticks with alternating CPU-only and GPU-only heat, sensor loss, resume and AC bounce.

An isolated Rust counting allocator measured 750,000 allocations in 500,000 conversions of four alternating ASCII and Unicode process names using the previous UTF-16 conversion. Reusing a 780-byte scratch buffer required zero allocations for that step. The session accumulator occupied 336 bytes and allocated nothing on the heap across 500,000 synthetic samples. The tests exclude OS enumeration, driver counters, JSON and rendering.

### Read-only device check

The unprivileged PT515-51 check reported `permission`. The separately approved sensor-only run returned mask 25 and three complete observations. CPU readings were 91, 88 and 86 °C during compilation. GPU remained at 64 °C and system temperature at 61 °C. Fan readings were 3,366, 5,285 and 5,342 RPM, with the third channel at 5,285 RPM in the last sample. This tests reading only. Active control, independent fan response and power restoration still need separate physical checks with matching software.

## Phase 10.7 Session insights

A standalone Windows x64 harness sampled the [insights accumulator](../crates/control/src/activity/insights.rs) 500,000 times per run at simulated four-second intervals. CPU load cycled through 0–100% and battery level fell by one point every 30 samples before resetting after 90 drops. The state occupied 328 bytes. A counting allocator recorded zero heap allocations during these samples. Mean computation time measured 213, 210 and 193 ns across three unoptimized runs. This excludes Windows queries, activity classification, IPC and rendering.

A separate simulated fan trace used both stock curves in independent mode, Smart Cooling on and 100,000 synthetic input temperatures from 35 to 100 °C. It included eight-second gaps. All 16,628 inputs at or above 90 °C requested full duty. All 23,611 hold samples kept or increased the previous request. The 15,697 returned cooling floors stayed between the measured temperature and 4 °C above it. This tests software requests only.

Repeat with a matching app and controller on the same machine and workload. Compare actual CPU time, memory, fan RPM reversals, temperature peaks and frame intervals over multiple sessions. Check stable games, 3D workloads, video and idle use on AC and battery. Collect a separate battery trace with adaptive brightness enabled and verify return to the original level when appropriate. No acoustic or battery-life gain has been established.

## Phase 10.6 AutoPilot decisions

On Windows x64, a test-profile harness created a [decision history](../crates/control/src/decisions.rs), recorded eight alternating pairs of `standby` and `workload`, then submitted the same `workload` 500,000 times through `black_box`. A counting wrapper around the Rust system allocator measured a 48-byte value and 192 bytes of retained heap requests. Each of three runs reported zero new allocations during the repeated observations. Mean times were 346, 299 and 278 ns per repeat. The snapshot was generated after timing. These measurements cover just the history operation. They exclude allocator overhead, IPC, rendering and sensor sampling.

For field validation, compare Standard before and after hiding the dashboard, then repeat with each of the other preferences on a matching controller build. Verify that a fresh session clears the list, that a hot game exit shows cooldown until the curve releases and that battery operation never raises the power profile. Measure the whole process tree separately with the same workload.

## Phase 10.5 display and lighting

Run `cargo test --locked -p rimepilot-control panel_inventory -- --ignored --nocapture` to enumerate the local panel. This read-only check on the PT515-51 showed 144 Hz, a listed matching 60 Hz mode, 101 brightness levels and a current value of 94%. Enumeration does not establish that a driver will accept a change.

With the owner's approval and matching builds, record the starting brightness, rate and keyboard timeout. Test each feature separately on battery, then combine them. Compare Preview with AutoPilot, exit to tray and return, reconnect AC, play video, start a registered game and try a manual adjustment. Test wake, a second display and end-of-session restoration. Confirm both the actual values and the stored preferences. Repeat resource measurements with all three options off and on. The automated tests use mock power, keyboard and display transitions for writes.

## Phase 10.4 battery checks

An isolated optimized Rust replay used 500,000 samples spaced 15 simulated seconds apart. Three runs measured 0.55–1.30 µs per record, forecast and 40-slot power plot. A separate one-second replay measured 39–95 ns for the charge policy and desk timer together. On this x64 build the meter occupied 992 bytes and the reserve policy 80 bytes. These figures exclude Windows queries, Slint models, rendering and process overhead. Other builds ran concurrently during some samples.

For a repeatable hardware check, start with the same workload and power source. Compare five minutes on Overview with five minutes in Battery Care. The panel should use the existing 15-second reports. Check the first estimate after three discharging samples, then verify invalidation on plugging in, wake and interrupted sampling. Compare activity sampling on AC, on battery and while idle with the same Preview settings. The game watcher and control deadlines should stay unchanged. Validate real discharge and the AC response separately with the owner's approval.

## Phase 10.3 activity worker

A local test-profile harness ran the standard-user activity worker alone on the PT515-51. It sampled Windows counters every three seconds without a renderer, elevated helper or hardware writes. The first 15-second measurement included initialization. Private bytes grew from 1.14 to 5.99 MiB and CPU time averaged 3.02% of one logical core. In a separate run, a 16-second interval after warm-up showed 5.95 MiB private bytes at both endpoints and no measurable CPU-time increment. All nine samples in that run contained GPU and dedicated-memory data. Dropping the worker handle disconnected the receiver.

These short observations include the test harness. They do not establish zero overhead or gaming performance. For a release comparison use the session sampler below with AutoPilot off and on under the same workload, power source and window state.

Run the read-only counter check on a Windows system with GPU performance counters using `cargo test --locked -p rimepilot-control live_gpu_counters -- --ignored --nocapture`. It exercises the [Windows PDH counter array API](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcounterarrayw) without opening the controller.

## Measuring an existing session

Use the [session sampler](../scripts/measure-session.ps1) with a running tray instance. It reads process counters without launching a helper or changing the window, control session or power plan.

```powershell
./scripts/measure-session.ps1 -Seconds 60 | ConvertTo-Json -Depth 6
```

For a [Windows service](windows-service.md) session, add `-IncludeService`. The SCM process is outside the tray process tree. This flag checks the running service PID and protected host path and includes the Service row in the totals. Without the flag the sampler measures only the tray and its children. The 9.2 figures below used the UAC helper.

With multiple instances, pass `-HostId` and the tray process ID. Use `-Raw` for the working set, commit and handle series. Each result includes a binary hash, group totals and private memory per component. A helper may be a sensor or frame reader. Confirm the access badge yourself and record it alongside your result.

Compare open and hidden states in separate runs with the same power source, selected profile, game detection and overlay settings. Keep the state steady throughout each run. A process starting or exiting during sampling invalidates that run. Compare **Control active** against the same status on both builds. A tray-only monitoring result cannot establish savings for control.

## Phase 9.6 · Smart startup and tray

Installed 0.3.4 on the same PT515-51, dashboard SHA-256 `C81EAD8ECA744E56001E0074569AF25C00CC7EE307CA9D961717CFC6928479C3`. On AC, the user saved **Auto on AC** and explicitly activated Auto. The dashboard exited while the same service stayed active. This measures a manually started session before signing out.

| State | Seconds | Samples | Private working set, mean | Tray share | Service share | CPU, total | Peak commit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Tray | 30.69 | 31 | 3.80 MiB | 2.09 MiB | 1.71 MiB | 0.013% | 5.18 MiB |

The first 9.6 build omitted both sensor data and profile actions in the field when the menu had no result at opening. Its synchronous wait was bounded to 100 ms. The revised menu opens immediately and updates on delivery. A Windows desktop test delays the response by 300 ms and checks the updated RPM text and enabled presets. The table above measures the original build.

Two processes, two additional handles and 0.05 MiB additional commit over the interval. GPU engine counters were unavailable. Compared with phase 9.5, the observed private working set was 0.20 MiB higher. These short intervals cannot establish a trend or show behavior during gameplay.

### Revised menu on the same laptop

The revised MSI installed successfully. Dashboard SHA-256 `89466CE6BD7B475C2AE66CBEB96C34807AA2679B90C650ABD20476A8894A232A`. With Auto manually active on AC, the user confirmed temperatures, fan speeds and all three preset entries after parking the dashboard. The menu was closed for the measurement. No profile change was tested.

| State | Seconds | Samples | Private working set, mean | Tray share | Service share | CPU, total | Peak commit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Tray | 30.89 | 31 | 4.34 MiB | 2.59 MiB | 1.76 MiB | 0.000% | 5.80 MiB |

The interval included only the host and service. Handle count fell by two, commit by 0.06 MiB and private working set by 0.03 MiB.

### Auto on AC after a Windows restart

On 2026-12-15 the PT515-51 restarted with the revised MSI installed. Explorer launched the registered host with `--hidden --auto-ac`. The service started in the same second. The user confirmed **Control active · Auto** in the tray without a UAC prompt. The [sign-in check](windows-service.md#validation-before-release) passed before and after sampling, with the same two processes throughout and no dashboard.

| State | Seconds | Samples | Private working set, mean | Tray share | Service share | CPU, total | Peak commit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Automatic sign-in on AC | 30.48 | 31 | 2.51 MiB | 1.38 MiB | 1.12 MiB | 0.000% | 5.09 MiB |

Sampling began about five minutes after startup. Peak private working set was 2.56 MiB. Handle count was unchanged, commit rose by 0.12 MiB and private working set by 0.05 MiB. Both revised-build runs report independently rounded means and CPU time normalized across 12 logical processors. Zero at the sampler's precision does not rule out brief activity. GPU counters were unavailable. The two runs had different dashboard histories. These short observations cannot establish a memory saving attributable to startup policy or long-term stability.

## Phase 9.5 · Installed service on Triton 500

Predator PT515-51 on AC, Auto, Smooth, maximized Pearl dashboard with five-minute history, 12 logical processors. Full MSI version 0.3.4, dashboard SHA-256 `D488A2605C492FC331B2171EF0BD43864250F13FEE2F107F05F08B3F1B148A49`. Initial activation used the installed service without a second Windows prompt. The service PID remained unchanged when the dashboard exited and reconnected.

| State | Seconds | Samples | Private working set, mean | Service share | CPU, total | Peak commit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Open | 30.91 | 29 | 76.24 MiB | 1.80 MiB | 3.774% | 157.34 MiB |
| Tray | 30.79 | 31 | 3.60 MiB | 1.76 MiB | 0.004% | 5.67 MiB |
| Restored | 30.81 | 31 | 74.47 MiB | 1.75 MiB | 2.641% | 157.58 MiB |

The open sample overlapped a local build. Compare the tray to the restored run for a less busy desktop. Tray included the host (1.84 MiB) and service only. Its handle and commit deltas were zero. GPU counters were unavailable in the tray. These short intervals cover one session without game tracking. They cannot establish game performance, long-term stability or battery life.

## Phase 9.4 · Service-only candidate

PT515-51 on AC, dashboard SHA-256 `10895D77C308FEBB64090681FAC88792B3289CAE1786ACF8933E8FC732A65268`. The service was not installed. These numbers characterize monitoring and the isolated renderer.

- A fresh hidden `--benchmark --inspect --smooth` tray used one process. Over 20.15 seconds and 19 samples the mean and peak private working set were 1.97 MiB. Peak commit was 2.70 MiB. CPU rounded to 0.000% and handles stayed constant. GPU counters were unavailable.
- The Smooth replay with the OpenGL wave recorded 1,879 intervals at 143.88 renders/s before presentation. Median interval was 6.947 ms, P95 was 8.206 ms and P99 was 10.133 ms. Render time P95 was 3.012 ms. This measures the dashboard, not in-game FPS.
- Run the [post-install checklist](windows-service.md#validation-before-release) before evaluating automatic sign-in or making active-service performance claims. Use `-IncludeService` for the process group.

## Phase 9.3 · Isolated checks

PT515-51 on AC, the same desktop as below. The 9.3 dashboard SHA-256 was `2C549A3CA45EDE953F0309FC37BD47EFDAC84A788D4A3BF07B6B53B73E4FC11E`. A separate 9.2 session remained parked. The first idle sample included unrelated processes and was discarded. The sampler now compares process start timestamps to exclude older processes after PID reuse.

A fresh hidden benchmark instance in monitoring mode used 1.97 MiB mean and peak private working set over 20.89 seconds with 21 samples and one process. CPU rounded to 0.000%, handles stayed constant and GPU counters were unavailable. **The service was not installed or running.** Active-service cost and installation still require testing.

Two Smooth replays with the GPU ribbon averaged 143.36 and 143.70 renders/s before presentation. P95 intervals were 8.506 and 8.472 ms, with P95 render times of 3.201 and 3.217 ms. A subsequent 9.2 replay on the same desktop averaged 143.51 renders/s, 8.376 ms P95 interval and 3.049 ms P95 render time. The short runs show similar throughput with slightly longer tail times in 9.3. They do not measure game FPS.

## Phase 9.2 · Active control field check

One user-approved session on an Acer PT515-51, BIOS V1.13, AC, 12 logical processors. The dashboard returned in Auto with the green **Control active** badge and fresh CPU, GPU and three fan readings. The same host and helper processes survived a full dashboard exit and replacement. No profile switch, hardware fault, game or sleep transition was requested. The development executable still reports 0.3.3. SHA-256 `CBED3BAF716426D0A0902397C92A9AD84FBB318EB8847E8EE2EFF0F9CE154401`.

| State in order | Seconds | Processes | CPU | Mean private MiB | Peak private MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before parking, visibility unverified | 20.44 | 3 | 0.000% | 72.23 | 72.35 |
| Tray with control | 30.46 | 2 | 0.000% | 5.61 | 5.62 |
| Reopened dashboard | 12.20 | 3 | 2.509% | 75.04 | 75.39 |
| Visible repeat, maximized Smooth | 20.50 | 3 | 2.611% | 75.07 | 75.17 |

Use the visible repeat for comparison. The first interval recorded no CPU or GPU activity and window visibility was not checked. Mean private working set in the tray was 3.05 MiB for the host and 2.56 MiB for the helper, about 92.5% lower in total than the visible repeat. A zero is subject to counter resolution. No GPU engine counter was available while parked. These short intervals cannot establish long-term memory behavior or predict gameplay cost. The working set includes private resident pages only.

The separate read-only Smooth replay produced 1,879 intervals at 144.05 renders/s with a P95 interval of 8.18 ms and P95 render time of 2.699 ms. Six Lite monitoring cycles had a median window detection time of 463 ms, P95 of 538 ms and 184 host handles at each parked checkpoint. These are separate workloads.

## Local results

Acer Predator Triton 500 PT515-51, 12 logical processors, Windows build 26300, 125% scale, AC, Pearl, English, FemtoVG release. The native dashboard uses Windows readings where available. Firmware access, active fan animation from live RPM, background control and gameplay are outside these results.

| State | Seconds | CPU | GPU | Mean private MiB | Peak private MiB | Change in private bytes (MiB) | Handle change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Open · Smooth | 120 | 1.570% | 2.064% | 66.06 | 66.47 | +0.12 | −1 |
| Open · Standard | 45 | 0.061% | 0.064% | 63.77 | 64.19 | +0.11 | 0 |
| Open · Lite | 45 | 0.064% | 0.091% | 63.34 | 64.11 | −0.36 | −1 |
| Minimized · Smooth | 30 | 0.004% | 0.000% | 60.55 | 60.57 | −0.16 | 0 |
| Tray · hidden launch | 30 | 0.000% | — | 1.93 | 1.94 | −0.07 | 0 |

These are single observations on one desktop. The Smooth run covered two one-minute chart windows. The private working set moved from 66.43 to 66.13 MiB. No sustained growth was evident in this interval. The small CPU difference between Standard and Lite does not establish a ranking. Other test processes ran during part of the minimized and hidden tray intervals and were excluded by PID.

**30 dashboard cycles passed.** Every renderer exited on parking. The host retained 183 handles at every checkpoint. Its private working set changed from 1.949 to 1.898 MiB and its private bytes from 2.652 to 2.562 MiB. Median window detection took 429 ms and the 95th percentile took 537 ms. This loop used Persian, Iris and Lite. A separate simulated Windows resume was acknowledged by the test renderer. Physical sleep is still pending.

The original 10 MiB private working set goal for the monitoring tray is met here. Minimize pauses sampling but keeps the window. Parking the monitoring dashboard in the tray releases the renderer. A connected controller keeps a resident client and needs its own measurements.

## Phase 5 idle check

A short repeat on the PT515-51 with game tracking **off**, on AC, Windows 26300, 12 logical processors. Each run used `validate.ps1 -Seconds 14 -Raw` with the indicated state and motion. The first run overlapped a build check. These single measurements describe idle behavior only. They do not measure frame capture or establish a change from the earlier build.

| State | Seconds | CPU | Mean private MiB | Handle change |
| --- | ---: | ---: | ---: | ---: |
| Open · Smooth | 14.52 | 2.278% | 63.65 | 0 |
| Open · Lite | 14.14 | 0.110% | 64.09 | 0 |
| Tray · hidden launch | 14.32 | 0.000% | 1.92 | 0 |

Release SHA-256 `EF26D44B763DCC19FAA4CD411F554769CA6F5001805D9E34743C02AC135E6BE1`. Standard-user ETW creation returned access denied in the isolated test. The elevated helper and real games remain untested. See the [overlay field checklist](gaming.md#field-checks-still-required). Include the separate frame helper in the active-session measurement if approved. The isolated benchmark host disables elevation and starts with tracking off.

## Phase 6 idle check

PT515-51 on AC, Windows 26300, 12 logical processors. Each state ran once after the build and tests finished, with the default layout, Pearl, English, FemtoVG, tracking off and no hardware session. The script warms up for four seconds. Run `validate.ps1 -Motion Smooth -State Open -Seconds 16 -Raw`, substitute Standard or Lite, then repeat with Smooth and Tray. These short intervals cannot establish a ranking between Standard and Lite or a sustained change relative to phase 5.

| State | Seconds | CPU | GPU | Mean private MiB | Peak private MiB | Handle change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Open · Smooth | 16.46 | 1.385% | 1.431% | 64.66 | 64.93 | 0 |
| Open · Standard | 16.40 | 0.103% | 0.112% | 64.72 | 64.92 | 0 |
| Open · Lite | 16.26 | 0.168% | 0.124% | 64.19 | 64.38 | 0 |
| Tray · hidden launch | 16.16 | 0.000% | — | 1.93 | 1.93 | 0 |

Release SHA-256 `727C4EB9ED404EA43C556A9682CF6D8C474FBABFE2DF2BA0CCE731403B924BCF`. Switching motion reduces the time spent drawing charts and leaves the graphics context resident. Profile the renderer and graphics allocations separately before adding further effects. A zero value represents the resolution of the sample. Live controls, tracking in the tray, real gameplay and battery performance still require independent runs.

## Phase 6.1 rendering

Compared two release builds of the native dashboard, both with the winged logo and the same Gaming fonts. The PT515-51 was on AC, Windows 26300, 12 logical processors, 125% scaling, Pearl, English, FemtoVG, default layout and solid background. Tracking and hardware sessions were off. Each state used the same four-second warmup followed by `validate.ps1 -Seconds 20 -Raw`. For Smooth, a second pair ran in reverse order with `-Seconds 30`. The table lists CPU as a percentage of total logical capacity and RAM as mean private working set of the host and renderer together.

| State | Seconds before / after | CPU before | CPU after | GPU before / after | MiB before | MiB after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Smooth | 20.30 / 20.32 | 1.642% | 1.365% | 1.393% / 1.451% | 64.68 | 64.96 |
| Smooth repeat | 30.10 / 30.88 | 1.635% | 1.290% | 1.514% / 1.180% | 64.61 | 64.39 |
| Standard | 20.17 / 20.46 | 0.084% | 0.102% | 0.137% / 0.124% | 64.21 | 64.37 |
| Lite | 20.27 / 20.59 | 0.103% | 0.108% | 0.139% / 0.132% | 64.60 | 64.30 |
| Minimized | 20.10 / 20.45 | 0.000% | 0.000% | 0.000% / 0.000% | 65.25 | 65.61 |
| Tray | 20.05 / 20.42 | 0.000% | 0.000% | — / — | 1.92 | 1.93 |

**Interpretation.** Weighting each of the two Smooth passes by its measured duration gives 1.638% CPU before and 1.320% after (about 19% lower), with 64.64 and 64.62 MiB respectively. The short runs do not establish a material reduction in open-window RAM. The tray option releases the renderer in monitoring mode. An active controller, pending approval or enabled game tracking keeps it resident. The hidden launch measurement covers the monitoring host alone. An additional 30.66 s baseline pass under a different executable name recorded 1.554% CPU and 120.00 MiB with two fewer handles at the end. The cause of this outlier is unknown. The table uses the original executable name on both sides, with the older binary in a separate folder for the repeat. The baseline Minimized and Tray measurements overlapped part of a build. A zero is subject to counter resolution.

**Smooth throughput.** Run [test-motion.ps1](../scripts/test-motion.ps1) separately from the idle tests. It launches an isolated, read-only Smooth dashboard and asks Slint to redraw continuously with `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console`. The script skips the first two reports. With ten complete one-second readings for each build, both averaged 143.90 FPS (143–144). This measures dashboard throughput. It cannot establish individual frame pacing, gameplay FPS or battery impact.

**What changed.** The navigation strip is cached in Smooth. The idle duty rings share path data. Unchanged temperatures and capability packets avoid rebuilding display models. Flat chart segments share a horizontal line while every original reading remains available for pinning and statistics. The dashboard makes at most one idle [Windows heap optimization request](https://learn.microsoft.com/en-us/windows/win32/api/heapapi/nf-heapapi-heapsetinformation) after initialization. The 1 s Smooth samples, 480 ms glide, fan animation, vector art and hover effects remain enabled. An experiment caching entire cards raised private memory to about 69 MiB and was dropped.

- Before SHA-256 `671A2F96DC4BB7B12AAB9B35AC752DFB065B1F272CED8C177F16E34DFF7D1B5A`
- After SHA-256 `090037EDCBB9FFB3985AAB7B6D26E69969B153C4651376E7F820BA138AA0C349`

## Phase 6.2 panel and renderer

Release SHA-256 `8A2CCFEB855C196D6668A5C16C4560169219277215ED7B0683C167839F09126D`. The same PT515-51 ran on AC with Windows 26300, 12 logical processors, 125% scaling, Pearl, English, FemtoVG and Smooth. Inspection only, with game tracking and material effects off. All states below used [validate.ps1](../scripts/validate.ps1) with four seconds of warmup and a 20-second observation. CPU covers total logical capacity. RAM is the mean private working set including the tray. All three initial runs had zero net handle change.

| State | Seconds | CPU | Busiest GPU engine | RAM (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Full dashboard | 20.44 | 1.389% | 2.290% | 64.47 |
| Direct Quick panel | 20.24 | 0.103% | 0.072% | 42.87 |
| Tray only | 20.09 | 0.000% | — | 1.92 |

Launching directly into Quick used about 34% less private RAM and 93% less CPU than the full dashboard in this run. Quick continues collecting bounded samples and skips chart generation and the dashboard scene. After switching from the full dashboard, the same renderer can retain allocations. The tray estimate applies only when the renderer has exited. No physical hardware write or active game was part of these runs.

[Renderer comparison](../scripts/test-renderer.ps1) isolates each renderer process without its tray. After the same warmup, a plain 1060 × 700 Slint surface averaged 35.37 MiB over 10.16 s. The full dashboard used 62.51 MiB over 10.20 s and a 404 × 280 Quick panel used 40.45 MiB over 10.09 s. The blank window includes shared initialization and graphics setup. The difference includes both rendering and monitoring work. This comparison cannot assign individual allocations to the graphics driver.

A separate back-to-back dashboard comparison used the 6.1 release above followed by 6.2 in identical 20-second Smooth runs. CPU measured 1.549% then 1.386%, busiest GPU engine 2.303% then 2.116%, and mean private RAM 64.35 MiB for both. The samples lasted 20.26 s and 20.29 s. CPU was about 10.5% lower in this pair. Background activity and the short observation limit generalization. Open dashboard RAM showed no improvement.

The [continuous redraw test](../scripts/test-motion.ps1) averaged 144.0 FPS across ten readings (all 144), compared with 143.9 FPS in the phase 6.1 test. Smooth keeps the 480 ms glide, animation timing and one-second samples. The fan gauge now uses two paths with shared geometry for active readings. Live fan animation, game impact, sign-in launch and mixed-DPI monitor changes still require field validation.

## Phase 6.3 motion and game coverage

Evaluate visible Smooth quality and time spent rendering during gameplay separately. Track private working set and memory trends without a fixed open-window memory ceiling.

Release SHA-256 `3D66392962FBFD129DAB2CDEA655441DA3EC2C8E39EF8C2395BE271C1CAB4D4F`. PT515-51 on AC, Windows 26300, 12 logical processors, 125% scale, Pearl, English, Smooth, monitoring only. Each run used a fresh process group, four seconds of warmup and a 16-second observation. CPU is the share of total logical capacity. RAM is the private working set of the host and renderer together.

| State | Seconds | CPU | Busiest GPU engine | Mean RAM in MiB | Peak RAM in MiB | Handle change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Dashboard | 16.55 | 1.290% | 1.390% | 64.78 | 64.92 | 0 |
| Covered, simulated | 16.26 | 0.056% | 0.023% | 64.51 | 64.62 | 0 |
| Quick, direct start | 16.17 | 0.105% | 0.099% | 43.48 | 43.89 | 0 |
| Minimized | 16.19 | 0.000% | 0.000% | 65.34 | 65.42 | 0 |
| Tray only | 16.09 | 0.000% | unavailable | 1.94 | 1.94 | 0 |
| Dashboard with Skia | 16.18 | 2.044% | 3.326% | 102.41 | 104.77 | +5 |

FemtoVG remains the default. Its synthetic covered run used about 96% less CPU than its visible dashboard run, with similar RAM. The tray-only result applies when no renderer, control session or tracking client is active. The short Skia run gained five handles and 5.3 MiB. Longer runs are required to distinguish cache growth from a leak.

The [pointer sweep](../scripts/test-motion.ps1) sends motion events directly to an isolated dashboard window. It verifies the target PID and title, uses a high resolution waitable timer and leaves the system pointer alone. The cycle crosses profile buttons, thermal cards, charts and the banner. With `-Natural` Slint schedules redraws normally. With `-Sweep` alone Slint continuously requests frames. The natural average uses the measured intervals. The forced average uses Slint’s per-second reports after skipping two. OpenGL timing uses up to 32,768 intervals after a two-second warmup at the end of scene rendering, before presentation. This includes scheduling gaps, and cannot measure input latency, actual displayed frames or game FPS.

| Smooth sweep | Mean renders/s | Intervals | Median | P95 | P99 | Longest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Normal scheduling | 136.28 | 1511 | 7.096 ms | 9.613 ms | 11.349 ms | 23.705 ms |
| Continuous redraw | 138.00 | 1516 | 7.089 ms | 9.578 ms | 11.280 ms | 15.979 ms |

Both runs used `-Seconds 10` plus startup time. The script posted 2,872 and 2,892 pointer messages respectively. Slower frames remain possible, especially when previewing several profiles in quick succession. A second continuous sweep ran the old 6.2 binary followed by the new 6.3 binary. The old one averaged 143.9 renders/s and the new one averaged 138.4, a decrease of about 3.8% with the new lighting and procedural ribbons. Without pointer input the 6.3 continuous redraw check reported 144 in all ten readings.

`-State Covered` is a synthetic rendering check. After two seconds of normal sampling, the isolated inspection dashboard takes the same drawing shortcut as when fully covered by a recognized game. It continues collecting bounded samples. It bypasses executable matching and has no real game, overlay, ETW or controller cost. Use [the gaming checklist](gaming.md#dashboard-work-during-a-game) for field comparisons.

## Phase 6.4 GPU wave

Release SHA-256 `88AE0A3837A9B47964ABE76A227667B220C28AA1C90582D99BD02470E61048EE`. PT515-51 on AC, GeForce RTX 2080 with Max-Q Design, 1920 × 1080 at 144 Hz, 125% scaling, Pearl, English, Smooth, FemtoVG. The same pointer sweep was run sequentially with `-Seconds 10` in the order shown. Each run posted approximately 2,890 movement messages to its own read-only window. The 6.3 control used the earlier release identified above.

| Rendering path | Mean renders/s | Intervals | Median | P95 | P99 | Longest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 6.3 CPU wave | 136.16 | 1511 | 7.135 ms | 9.343 ms | 10.787 ms | 22.158 ms |
| 6.4 GPU wave | 143.41 | 1594 | 6.924 ms | 8.598 ms | 10.778 ms | 21.230 ms |
| 6.4 CPU fallback | 135.43 | 1493 | 7.097 ms | 9.924 ms | 12.854 ms | 21.661 ms |
| 6.4 GPU, continuous redraw | 143.70 | 1586 | 6.940 ms | 8.354 ms | 10.201 ms | 13.965 ms |
| 6.4 GPU wave, repeat | 142.77 | 1572 | 6.927 ms | 8.730 ms | 10.451 ms | 22.746 ms |

The two GPU runs with normal scheduling averaged 143.09 renders/s. P95 improved in both runs. Isolated intervals still reached 22.746 ms, over three refresh periods. These are renderer timings before presentation. The runs cannot confirm what each refresh actually displayed.

For a separate five-second launch check, forced redraws registered 144 renders/s in each one-second reading. With no injected pointer input, the GPU wave drew 129 times in the whole process including startup. The full sweeps drew the wave 975 and 958 times respectively. Slint continues reusing the texture between wave changes.

Use `-RequireGpuWave` to fail a sweep when the shader falls back or never updates. Use `-CpuWave` for the CPU control on the same renderer. Repeat on a physical 165 Hz display with Windows configured for that rate. Compare the long tail and missed refreshes with the 6.06 ms refresh interval alongside the 6.94 ms reference for 144 Hz. A 165 Hz result is still outstanding.

### Resource check

The same monitoring configuration used four seconds of warmup and a 16-second sample. All four runs had zero net handle change. CPU is the share of total logical capacity. RAM includes both the tray host and dashboard private working sets.

| State | Seconds | CPU | Busiest GPU engine | Mean RAM in MiB | Peak RAM in MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 6.4 open | 16.34 | 1.491% | 3.964% | 65.10 | 65.39 |
| 6.4 covered, simulated | 16.21 | 0.048% | 0.054% | 63.88 | 64.72 |
| 6.3 open, recheck | 16.34 | 1.123% | 1.318% | 64.78 | 64.84 |
| 6.4 open, recheck | 16.16 | 1.410% | 3.555% | 64.59 | 65.36 |

The open Smooth dashboard used more CPU and GPU time than 6.3 on this system. Mean memory stayed near 65 MiB. A separate experiment caching the composed background once the wave settled gave 3.815% on the busiest engine, inside the range above, so that change was left out. GPU clocks and other applications can affect these short runs. The simulated covered check bypasses game matching, HUD, ETW and hardware control. Measure an actual gaming session before drawing conclusions about game FPS, thermals or battery life.

## Phase 6.5 Adaptive rendering

Release SHA-256 `E9C5154FFB127F2AA53095A72F54B3181BF452525ACAA2CFE8A7E81C845E090C`. Same PT515-51 on AC, Windows build 26300, 12 logical processors, RTX 2080 Max-Q, 1920 × 1080 at 144 Hz, 125% scaling. Both builds used English, Pearl, Smooth and FemtoVG with read-only monitoring. Measurements include the host and dashboard. CPU is normalized across logical processors. GPU is the busiest engine attributed to the app. Memory is the private working set.

### Stationary dashboard

With a four-second warmup per launch, run `validate.ps1 -Motion Smooth -State Open -Seconds 16` using each build. Reverse the order for the second pair. Repeat with `-Seconds 60 -Raw` for the longer pair. Use `-BuildFolder` to select a saved build under `target`.

| Build and state | Seconds | CPU | GPU | Mean private MiB | Peak private MiB | Handle change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 6.4 open | 16.55 | 1.715% | 2.701% | 64.85 | 65.54 | 0 |
| 6.5 open | 16.32 | 2.107% | 1.097% | 64.81 | 65.61 | 0 |
| 6.5 open | 16.29 | 2.087% | 1.145% | 66.32 | 66.44 | 0 |
| 6.4 open | 16.30 | 1.749% | 2.749% | 64.85 | 65.45 | 0 |
| 6.5 open | 60.13 | 0.686% | 1.169% | 65.74 | 66.50 | 1 |
| 6.4 open | 60.10 | 1.723% | 2.679% | 64.52 | 65.43 | -1 |
| 6.5 covered, simulated | 16.35 | 0.000% | 0.000% | 65.62 | 66.11 | 0 |

The two short pairs averaged 2.725% → 1.121% on the busiest GPU engine, a 59% reduction. CPU increased from 1.732% to 2.097%, up 0.365 percentage points. Mean private memory changed from 64.85 to 65.57 MiB. The 60-second pair reduced GPU by 56% and CPU by 60%, with 1.22 MiB more mean private memory. The CPU results differ by run length. One longer pair cannot establish a consistent CPU improvement. The final handle count in the longer 6.5 run was one above the initial count, with private bytes down 2.11 MiB. Longer soak tests are needed for leak detection.

Covered used `-State Covered -Seconds 16`. Both timing counters rounded to zero in this sample. Sampling continued. This scenario bypasses game matching, HUD rendering and frame capture. It cannot establish zero overhead or predict game FPS. A desktop test separately feeds synthetic RPM and temperatures during coverage and checks the restored values. A physical RPM source, live gaming and 165 Hz remain field tests.

### Pointer movement

Run `test-motion.ps1 -Natural -Sweep -RequireGpuWave -Seconds 10` sequentially. Both versions used the GPU path. Timing covers renderer intervals before presentation. The display, compositor and game can have different frame times.

| Build | Mean renders/s | Intervals | Median | P95 | P99 | Longest |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 6.5 | 144.05 | 1603 | 6.942 ms | 7.771 ms | 9.149 ms | 11.394 ms |
| 6.4 | 143.66 | 1585 | 6.938 ms | 7.897 ms | 9.794 ms | 14.044 ms |
| 6.5 | 144.03 | 1594 | 6.940 ms | 7.708 ms | 8.702 ms | 12.079 ms |

At 144 Hz the refresh interval is 6.94 ms. Both 6.5 runs reached about 144 renders/s on average. P95 still exceeded a single refresh period. GPU clocks and background activity can change these measurements.

## Phase 7.2 · Smooth rendering

The local comparison used an Acer PT515-51 on AC, Windows 26300, 12 logical processors, RTX 2080 Max-Q, 144 Hz, 125% scale, English, Pearl and FemtoVG. Both sides used the same Rust timing and input code. The baseline used the Slint files from `f66398e`. Each side had four 12-second replay runs with 13.02–13.06 seconds of measured intervals. A preliminary block contained a 5.63-second sample. The entire comparison was repeated with a minimum duration check.

| UI | Renders/s | Render P95 | Interval P95 | Interval P99 | Mean median absolute deviation | Worst interval |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.3.2 with replay probe | 142.97 | 5.960 ms | 8.602 ms | 11.279 ms | 374 µs | 19.30 ms |
| Phase 7.2 | 142.79 | 5.648 ms | 8.327 ms | 11.508 ms | 350 µs | 21.43 ms |

Render P95 fell by 5.2% and interval P95 by 3.2%. P99 and the largest gap increased. Intervals above 1.5 times the individual run median occurred 113 times in 7,461 intervals before and 115 times in 7,446 after. Throughput was similar. These short tests show a smaller typical deviation with occasional longer stalls. They cannot establish a consistent 6.94 ms deadline or predict results at 165 Hz.

Separate runs of the working build used the same desktop with the replay and timing probe disabled. The visible dashboard averaged 0.861% CPU, 1.613% on the busiest GPU engine and 65.16 MiB private working set over 30.10 s. Simulated coverage averaged 0.026% CPU and 64.56 MiB over 15.19 s. A tray-only host averaged 1.95 MiB over 15.22 s with CPU below counter resolution. An earlier covered run failed its window or process check and was excluded. The validation script now reports unexpected process membership, hiding and minimization separately.

### Reproduce the comparison

Use [compare-motion.ps1](../scripts/compare-motion.ps1) with two release binaries in separate build folders. Save a baseline before changing the code or place the unpacked 0.3.2 portable executable under `target/baseline/release/`. Keep its bundled notices with the executable. The default comparison uses two four-run blocks in opposite order (ABBA, BAAB), with no concurrent build. It requires the GL wave, distinct executable hashes, consistent power at the boundaries and at least the requested interval duration in every run.

```powershell
.\scripts\build.ps1 -BuildFolder native
$report = .\scripts\compare-motion.ps1 -Baseline baseline -Candidate native -Seconds 12
$report.Summary
$report | ConvertTo-Json -Depth 7 | Set-Content target/comparison.json
```

For builds containing the 7.2 probe, add `-Replay` to the comparison or run `.\scripts\test-motion.ps1 -Replay -Natural -RequireGpuWave` for a single build. This runs the motion path in Slint logical coordinates on the default 1060 × 700 dashboard. A timer requests a move every 4 ms and uses elapsed time for the trajectory. The event loop determines actual delivery. The script requires both a wave phase change beyond the neutral position and an active chart cursor after warmup. No clicks are sent. The timer only exists with the explicit benchmark, inspection, timing and replay flags.

Use the external Windows sweep to compare with unmodified 0.3.2. Windows can send leave events when the real pointer is outside the window, so the number of wave draws can vary even at the same message rate. Compare replay with replay and external sweeps with external sweeps.

The summary averages the per-run rates and per-run P95 and P99 values with equal weight. Worst gap is the maximum over all runs. The pointer loop includes three extra seconds for startup. The [probe](../crates/app/src/pacing.rs) discards the first two seconds after the first frame. The actual interval total is recorded in microseconds. The probe stores up to 32,768 samples per series in memory and reports on teardown. Normal launches skip it.

- **Interval** measures time between consecutive Slint `AfterRendering` calls. The new probe also reports the median absolute deviation and the number of intervals longer than 1.5 times the observed median. Gaps can include intentional idle time.
- **Render** measures elapsed time from `BeforeRendering` to `AfterRendering`, including the wave pass and any driver waits in that span. It does not isolate GPU execution.
- **Between** covers the previous `AfterRendering` to the next `BeforeRendering`. Presentation, scheduling, input and application work may all contribute. The two stage totals add up to the interval total within microsecond rounding. Their percentiles need to be read separately.

The 0.3.2 executable supplies only the interval series. The script leaves missing stages empty. These measurements describe the dashboard renderer before presentation. Use a display capture or separate presentation trace to evaluate on-screen pacing.

## Phase 8.5 · Motion and resources

The local comparison used a PT515-51 on AC, Windows 26300, 12 logical processors, RTX 2080 Max-Q, 1920 × 1080 at 144 Hz, 125% scaling, Pearl, English, Smooth and FemtoVG with the GL wave. Each build ran four times in ABBA then BAAB order. The internal replay crossed the profile controls, thermal cards, plots and banner. No rate cap or lower resolution was introduced.

| Build | Renders/s | Render P95 | Interval P95 | Interval P99 | MAD | Long intervals | Worst gap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8.4 | 143.80 | 4.941 ms | 7.964 ms | 9.823 ms | 251.8 µs | 61 / 7,492 | 18.528 ms |
| 8.5 | 143.98 | 2.579 ms | 7.949 ms | 10.188 ms | 221.8 µs | 64 / 7,514 | 19.434 ms |

Render P95 fell by 47.8% with the new dashboard, including stable icon tints blended during profile transitions. The change in interval P95 was small. Interval P99 rose by 0.365 ms and the longest gap increased. This measures renderer callbacks before presentation. It does not establish a locked refresh rate, game FPS or behavior at 165 Hz.

| Build and state | Time | CPU | Busiest GPU engine | Mean private working set | Peak |
| --- | ---: | ---: | ---: | ---: | ---: |
| 8.5 open | 40.75 s | 0.511% | 1.292% | 66.19 MiB | 66.52 MiB |
| 8.4 open | 40.50 s | 0.611% | 1.446% | 65.86 MiB | 66.13 MiB |
| 8.5 simulated cover | 16.16 s | 0.024% | 0.000% | 51.28 MiB | 65.31 MiB |
| 8.5 tray | 12.13 s | 0.000% | unavailable | 1.96 MiB | 1.96 MiB |

These are single short runs of the host and its renderer where present. The open dashboard used 0.33 MiB more mean private working set than 8.4. During simulated cover the working set dropped by 19.86 MiB while commit dropped by only 0.68 MiB. Do not treat this as a repeatable reduction in allocations. Zero CPU or GPU can reflect counter precision. Live RPM, charge transitions, a real game and long-term memory behavior require separate runs.

The local executable SHA-256 values were `6BE2AF76D4307B71151A8B0D7682B2E28D2931446829B4AC87B76BCDB06C3625` for 8.4 and `B5D35D09E3F1CBC33434F463FAC1EF34E70A15D98D4037607E8EC289580670BC` for 8.5.

For a repeatable comparison use the same AC source, display mode, DPI, renderer and layout, with no build running. Test the final binaries in separate folders. Start with the dashboard in inspection mode and leave hardware access off.

```powershell
$report = .\scripts\compare-motion.ps1 -Baseline phase84 -Candidate phase85 -Blocks 2 -Replay -Seconds 12
$report.Summary | Format-List
$report | ConvertTo-Json -Depth 8 > target/phase85-results.json
foreach ($build in 'phase85','phase84') {
    .\scripts\validate.ps1 -BuildFolder $build -State Open -Motion Smooth -Seconds 40 -Raw
}
.\scripts\validate.ps1 -BuildFolder phase85 -State Covered -Motion Smooth -Seconds 16 -Raw
.\scripts\validate.ps1 -BuildFolder phase85 -State Tray -Motion Smooth -Seconds 12 -Raw
```

Mean P95 and P99 average the per-run percentiles. MAD measures the median absolute deviation from the median interval per run. Long intervals exceed 1.5 times their own run's median. The reported percentage pools the counts across runs. Unknown stages on older builds remain empty.

For an individual interaction, use the external sweep on the unmodified English layout at 1060 × 700 logical pixels. `Charts` visits CPU and memory. `Metrics` also crosses Battery Care. Other options are `Profiles`, `Thermals`, `Battery`, `Banner` and the default `All`. A stationary or intermittently obscured target can yield fewer frames. External pointer messages do not prove that the window accepted each input. Use the internal replay for build comparisons.

```powershell
.\scripts\test-motion.ps1 -BuildFolder phase85 -Natural -Sweep -SweepRegion Charts -Seconds 5
```

## Repeat the automated checks

Use PowerShell 7 from the repository root on an interactive Windows desktop. Close other test windows, keep the same scaling, power plan and background workload, and leave the pointer outside the dashboard. Record the device, driver, scale and build alongside results. Compare multiple runs before drawing performance conclusions.

```powershell
.\scripts\build.ps1 -Test -Desktop -Lint
.\scripts\validate.ps1 -State Open -Motion Smooth -Seconds 120 -Raw |
    ConvertTo-Json -Depth 6 | Set-Content target/smooth.json
.\scripts\validate.ps1 -State Open -Motion Standard -Seconds 45
.\scripts\validate.ps1 -State Open -Motion Lite -Seconds 45
.\scripts\validate.ps1 -State Quick -Seconds 30
.\scripts\test-renderer.ps1 -Seconds 10
.\scripts\test-motion.ps1 -RequireGpuWave -Seconds 5
.\scripts\test-motion.ps1 -Sweep -Natural -RequireGpuWave -Seconds 10
.\scripts\test-motion.ps1 -Sweep -Natural -CpuWave -Seconds 10
.\scripts\test-motion.ps1 -Sweep -Seconds 10
.\scripts\validate.ps1 -State Covered -Motion Smooth -Seconds 16
.\scripts\validate.ps1 -State Open -Skia -Seconds 16
.\scripts\validate.ps1 -State Minimized -Seconds 30
.\scripts\validate.ps1 -State Tray -Seconds 30
.\scripts\test-tray.ps1 -Cycles 30 |
    ConvertTo-Json -Depth 5 | Set-Content target/cycles.json
```

[validate.ps1](../scripts/validate.ps1) launches one isolated process group in a fixed state. Tray starts hidden. Open, Quick and Minimized include the host and renderer. Quick starts directly in the compact view. A panel entered from an existing full dashboard can retain graphics caches. The script checks the process group, window state and power source at each sample. It waits four seconds before sampling, then observes roughly once per second. The output includes a binary SHA-256, OS version and processor count. Use `-Raw` for the memory and handle series. Output stays local.

- CPU is the sum of process CPU time deltas normalized by elapsed time and logical processor count. GPU uses the busiest engine by average running time. A missing GPU counter produces null. Zero can mean activity below the measurement resolution.
- Private working set covers resident pages private to the measured processes. Private bytes measure committed private memory. Neither includes all GPU allocations. The sampler runs in a separate process. Unrelated desktop activity can still influence the result.
- [test-tray.ps1](../scripts/test-tray.ps1) sends a simulated resume notification only to its own host and requires a renderer acknowledgement. Its optional loop opens a Persian Lite dashboard, minimizes and restores it, alternates window close with the tray command, verifies renderer exit and records host counters. Open times include polling and process checks. They indicate window detection, not a fully painted dashboard.
- [Counter fixtures](../scripts/test-bench.ps1) check CPU normalization, missing counters, per-engine GPU aggregation, memory changes and process churn. The Rust tests check CPU baseline reset, pin clearing, late GPU replies, paused resume, missing batteries and AC changes. A synthetic history test feeds 864,100 points at 200 ms intervals and checks the 301-sample bound. This exercises the buffer independently of frame rendering.

For a longer leak check, use `-Seconds 1800 -Raw` and repeat the lifecycle loop. Inspect private bytes and handle counts after warmup and chart saturation. Persistent growth across repeated runs warrants profiling. A stable short sample cannot rule out slow leaks.

## Field tests still pending

**Battery.** On battery power, keep the display brightness and power plan fixed. Compare the same motion and window state on AC and battery. The battery scenario rejects AC and unknown sources. CPU activity and memory do not establish battery runtime.

```powershell
.\scripts\validate.ps1 -Scenario Battery -State Open -Motion Standard -Seconds 120
```

**Gaming.** Start a game yourself and identify its process ID in Task Manager. Use the same scene, display mode, frame cap and settings for each pass. Tray avoids opening a window over the game. Use Open on a second display if available. Replace 1234 with the game's PID. The script checks that the process is alive throughout the sample. It measures RimePilot only and cannot verify scene activity or FPS.

```powershell
.\scripts\validate.ps1 -Scenario Gaming -GameProcessId 1234 -State Tray -Seconds 120
```

**Physical sleep and resume.** Start the command, wait for chart samples, pin a point and put Windows to sleep manually when convenient. Wake the laptop and verify the pin clears, the CPU starts a fresh interval and available temperatures repopulate. Repeat with Minimized and confirm the window stays minimized. The script waits up to five minutes for the renderer to acknowledge a resume notification before warmup. A notification alone cannot prove a physical power transition.

```powershell
.\scripts\validate.ps1 -Scenario Resume -State Open -Seconds 60
.\scripts\validate.ps1 -Scenario Resume -State Minimized -Seconds 60
```

Repeat on a second laptop. Keep results separate for each device and for any future live control tests.
