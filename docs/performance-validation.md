# Native performance validation

These measurements follow the [roadmap](roadmap.md). The [Slint desktop](../prototypes/slint/README.md) runs in read-only monitoring mode for all measurements below. No helper, controller, game launcher, power-plan change or automatic sleep is involved.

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

**Smooth throughput.** Run [test-motion.ps1](../prototypes/slint/test-motion.ps1) separately from the idle tests. It launches an isolated, read-only Smooth dashboard and asks Slint to redraw continuously with `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console`. The script skips the first two reports. With ten complete one-second readings for each build, both averaged 143.90 FPS (143–144). This measures dashboard throughput. It cannot establish individual frame pacing, gameplay FPS or battery impact.

**What changed.** The navigation strip is cached in Smooth. The idle duty rings share path data. Unchanged temperatures and capability packets avoid rebuilding display models. Flat chart segments share a horizontal line while every original reading remains available for pinning and statistics. The dashboard makes at most one idle [Windows heap optimization request](https://learn.microsoft.com/en-us/windows/win32/api/heapapi/nf-heapapi-heapsetinformation) after initialization. The 1 s Smooth samples, 480 ms glide, fan animation, vector art and hover effects remain enabled. An experiment caching entire cards raised private memory to about 69 MiB and was dropped.

- Before SHA-256 `671A2F96DC4BB7B12AAB9B35AC752DFB065B1F272CED8C177F16E34DFF7D1B5A`
- After SHA-256 `090037EDCBB9FFB3985AAB7B6D26E69969B153C4651376E7F820BA138AA0C349`

## Phase 6.2 panel and renderer

Release SHA-256 `8A2CCFEB855C196D6668A5C16C4560169219277215ED7B0683C167839F09126D`. The same PT515-51 ran on AC with Windows 26300, 12 logical processors, 125% scaling, Pearl, English, FemtoVG and Smooth. Inspection only, with game tracking and material effects off. All states below used [validate.ps1](../prototypes/slint/validate.ps1) with four seconds of warmup and a 20-second observation. CPU covers total logical capacity. RAM is the mean private working set including the tray. All three initial runs had zero net handle change.

| State | Seconds | CPU | Busiest GPU engine | RAM (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Full dashboard | 20.44 | 1.389% | 2.290% | 64.47 |
| Direct Quick panel | 20.24 | 0.103% | 0.072% | 42.87 |
| Tray only | 20.09 | 0.000% | — | 1.92 |

Launching directly into Quick used about 34% less private RAM and 93% less CPU than the full dashboard in this run. Quick continues collecting bounded samples and skips chart generation and the dashboard scene. After switching from the full dashboard, the same renderer can retain allocations. The tray estimate applies only when the renderer has exited. No physical hardware write or active game was part of these runs.

[Renderer comparison](../prototypes/slint/test-renderer.ps1) isolates each renderer process without its tray. After the same warmup, a plain 1060 × 700 Slint surface averaged 35.37 MiB over 10.16 s. The full dashboard used 62.51 MiB over 10.20 s and a 404 × 280 Quick panel used 40.45 MiB over 10.09 s. The blank window includes shared initialization and graphics setup. The difference includes both rendering and monitoring work. This comparison cannot assign individual allocations to the graphics driver.

A separate back-to-back dashboard comparison used the 6.1 release above followed by 6.2 in identical 20-second Smooth runs. CPU measured 1.549% then 1.386%, busiest GPU engine 2.303% then 2.116%, and mean private RAM 64.35 MiB for both. The samples lasted 20.26 s and 20.29 s. CPU was about 10.5% lower in this pair. Background activity and the short observation limit generalization. Open dashboard RAM showed no improvement.

The [continuous redraw test](../prototypes/slint/test-motion.ps1) averaged 144.0 FPS across ten readings (all 144), compared with 143.9 FPS in the phase 6.1 test. Smooth keeps the 480 ms glide, animation timing and one-second samples. The fan gauge now uses two paths with shared geometry for active readings. Live fan animation, game impact, sign-in launch and mixed-DPI monitor changes still require field validation.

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

The [pointer sweep](../prototypes/slint/test-motion.ps1) sends motion events directly to an isolated dashboard window. It verifies the target PID and title, uses a high resolution waitable timer and leaves the system pointer alone. The cycle crosses profile buttons, thermal cards, charts and the banner. With `-Natural` Slint schedules redraws normally. With `-Sweep` alone Slint continuously requests frames. The natural average uses the measured intervals. The forced average uses Slint’s per-second reports after skipping two. OpenGL timing uses up to 32,768 intervals after a two-second warmup at the end of scene rendering, before presentation. This includes scheduling gaps, and cannot measure input latency, actual displayed frames or game FPS.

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

## Repeat the automated checks

Use PowerShell 7 from the repository root on an interactive Windows desktop. Close other test windows, keep the same scaling, power plan and background workload, and leave the pointer outside the dashboard. Record the device, driver, scale and build alongside results. Compare multiple runs before drawing performance conclusions.

```powershell
.\prototypes\slint\build.ps1 -Test -Desktop -Lint
.\prototypes\slint\validate.ps1 -State Open -Motion Smooth -Seconds 120 -Raw |
    ConvertTo-Json -Depth 6 | Set-Content target/smooth.json
.\prototypes\slint\validate.ps1 -State Open -Motion Standard -Seconds 45
.\prototypes\slint\validate.ps1 -State Open -Motion Lite -Seconds 45
.\prototypes\slint\validate.ps1 -State Quick -Seconds 30
.\prototypes\slint\test-renderer.ps1 -Seconds 10
.\prototypes\slint\test-motion.ps1 -RequireGpuWave -Seconds 5
.\prototypes\slint\test-motion.ps1 -Sweep -Natural -RequireGpuWave -Seconds 10
.\prototypes\slint\test-motion.ps1 -Sweep -Natural -CpuWave -Seconds 10
.\prototypes\slint\test-motion.ps1 -Sweep -Seconds 10
.\prototypes\slint\validate.ps1 -State Covered -Motion Smooth -Seconds 16
.\prototypes\slint\validate.ps1 -State Open -Skia -Seconds 16
.\prototypes\slint\validate.ps1 -State Minimized -Seconds 30
.\prototypes\slint\validate.ps1 -State Tray -Seconds 30
.\prototypes\slint\test-tray.ps1 -Cycles 30 |
    ConvertTo-Json -Depth 5 | Set-Content target/cycles.json
```

[validate.ps1](../prototypes/slint/validate.ps1) launches one isolated process group in a fixed state. Tray starts hidden. Open, Quick and Minimized include the host and renderer. Quick starts directly in the compact view. A panel entered from an existing full dashboard can retain graphics caches. The script checks the process group, window state and power source at each sample. It waits four seconds before sampling, then observes roughly once per second. The output includes a binary SHA-256, OS version and processor count. Use `-Raw` for the memory and handle series. Output stays local.

- CPU is the sum of process CPU time deltas normalized by elapsed time and logical processor count. GPU uses the busiest engine by average running time. A missing GPU counter produces null. Zero can mean activity below the measurement resolution.
- Private working set covers resident pages private to the measured processes. Private bytes measure committed private memory. Neither includes all GPU allocations. The sampler runs in a separate process. Unrelated desktop activity can still influence the result.
- [test-tray.ps1](../prototypes/slint/test-tray.ps1) sends a simulated resume notification only to its own host and requires a renderer acknowledgement. Its optional loop opens a Persian Lite dashboard, minimizes and restores it, alternates window close with the tray command, verifies renderer exit and records host counters. Open times include polling and process checks. They indicate window detection, not a fully painted dashboard.
- [Counter fixtures](../prototypes/slint/test-bench.ps1) check CPU normalization, missing counters, per-engine GPU aggregation, memory changes and process churn. The Rust tests check CPU baseline reset, pin clearing, late GPU replies, paused resume, missing batteries and AC changes. A synthetic history test feeds 864,100 points at 200 ms intervals and checks the 301-sample bound. This exercises the buffer independently of frame rendering.

For a longer leak check, use `-Seconds 1800 -Raw` and repeat the lifecycle loop. Inspect private bytes and handle counts after warmup and chart saturation. Persistent growth across repeated runs warrants profiling. A stable short sample cannot rule out slow leaks.

## Field tests still pending

**Battery.** On battery power, keep the display brightness and power plan fixed. Compare the same motion and window state on AC and battery. The battery scenario rejects AC and unknown sources. CPU activity and memory do not establish battery runtime.

```powershell
.\prototypes\slint\validate.ps1 -Scenario Battery -State Open -Motion Standard -Seconds 120
```

**Gaming.** Start a game yourself and identify its process ID in Task Manager. Use the same scene, display mode, frame cap and settings for each pass. Tray avoids opening a window over the game. Use Open on a second display if available. Replace 1234 with the game's PID. The script checks that the process is alive throughout the sample. It measures RimePilot only and cannot verify scene activity or FPS.

```powershell
.\prototypes\slint\validate.ps1 -Scenario Gaming -GameProcessId 1234 -State Tray -Seconds 120
```

**Physical sleep and resume.** Start the command, wait for chart samples, pin a point and put Windows to sleep manually when convenient. Wake the laptop and verify the pin clears, the CPU starts a fresh interval and available temperatures repopulate. Repeat with Minimized and confirm the window stays minimized. The script waits up to five minutes for the renderer to acknowledge a resume notification before warmup. A notification alone cannot prove a physical power transition.

```powershell
.\prototypes\slint\validate.ps1 -Scenario Resume -State Open -Seconds 60
.\prototypes\slint\validate.ps1 -Scenario Resume -State Minimized -Seconds 60
```

Repeat on a second laptop. Keep results separate for each device and for any future live control tests. See [earlier measurements](../prototypes/slint/measurements-archive.md) for historical comparisons.
