# Slint pilot measurements through phase 1.4

For the current validation protocol and results, see [Performance validation](../../docs/performance-validation.md). These historical results cover different dashboard designs, renderer lifetimes and sample lengths.

## Phase 1.4 · Dashboard measurements

Short monitoring runs on the PT515-51 at 125% scaling, Pearl, release FemtoVG, 10 seconds per state after warmup. The dashboard displayed Windows GPU temperature. Acer sensor access was restricted. These runs exclude elevated sessions, live fan rotation and gameplay.

| Motion | Dashboard CPU | Dashboard GPU | Private MiB | Tray MiB | Launch ms | Restore ms |
|---|---:|---:|---:|---:|---:|---:|
| Smooth | 2.299% | 1.923% | 66.19 | 1.97 | 457 | 423 |
| Standard | 0.013% | 0.085% | 63.93 | 1.95 | 535 | 402 |
| Lite | 0.077% | 0.030% | 64.36 | 1.96 | 509 | 451 |

Smooth updates usage once per second with animated charts. Standard and Lite use two-second intervals. The small differences between Standard and Lite need longer runs to interpret. Tray CPU was below sampling resolution and the tray had no GPU counter.

## Phase 1.3 · Native preview measurements

Predator PT515-51 on Windows x64 at 125% display scaling, release FemtoVG, 15 seconds per state after warmup. These samples include the tray host and open dashboard together, then the host alone. The Slint runs used inspection mode. A separate original RimePilot instance was already running during the first pass and excluded by process ID. Other desktop activity and pointer input were not controlled. The final pass followed fixes to curve input and chart refresh.

| Pass | Mode | Dashboard CPU | Dashboard GPU | Dashboard MiB | Tray CPU | Tray MiB | Launch ms | Restore ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| First | Smooth | 1.620% | 0.806% | 58.18 | 0.000% | 1.93 | 608 | 454 |
| First | Lite | 1.084% | 0.456% | 62.28 | 0.000% | 1.94 | 539 | 479 |
| Final | Smooth | 0.247% | 0.342% | 57.98 | 0.000% | 1.92 | 453 | 405 |
| Final | Lite | 0.043% | 0.054% | 56.90 | 0.000% | 1.96 | 480 | 435 |

In monitoring mode the tray stays below 10 MiB. The spread in CPU readings warrants repeated controlled measurements before drawing conclusions about power use. No GPU counter was available for the tray. These results do not cover a hidden connected client, live firmware control, gaming, or sleep and resume.

## Phase 1.2 · Tray and motion measurements

Local Windows x64 release, Predator PT515-51, 125% display scaling, FemtoVG, 15 seconds per state after warmup. Each open measurement covers both processes. Hiding the dashboard left one resident process. No gaming or hardware control session was active.

| Mode | Dashboard CPU | Dashboard GPU | Dashboard MiB | Tray CPU | Tray MiB | Launch ms | Restore ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Smooth | 0.223% | 0.407% | 58.66 | 0.000% | 1.92 | 467 | 414 |
| Lite | 0.009% | 0.053% | 55.86 | 0.000% | 1.91 | 447 | 415 |

No tray GPU counter was available. The old warm tray used 54.45 MiB and restored in 19 ms in one earlier run. The new tray releases the renderer and pays for a fresh startup on restore. These are short individual observations. For the lowest measured cost, hide to the tray or use Lite while the window is open.

## Historical results · Phase 1.1 · Predator PT515-51

These two runs used the original pilot UI, before the wing logo, sunset illustration and instrument redesign.

Windows, NVIDIA RTX 2080 Max-Q, 125% display scaling, English release builds, no gaming workload or control session. Slint 1.19.1, Rust 1.100.1. The first pass used 20 seconds per state. The second used 15 seconds, reversed the order and included the final battery indicator and tooltip adjustments. Both passes sampled the whole application process group.

| Run | UI | Processes | Dashboard CPU | Dashboard GPU | Dashboard MiB | Tray CPU | Tray GPU | Tray MiB | Launch ms | Restore ms |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A | FemtoVG | 1 | 0.013% | 0.014% | 51.26 | 0.000% | 0.000% | 51.04 | 1009 | 18 |
| A | Skia | 1 | 0.957% | 1.135% | 93.29 | 0.013% | 0.000% | 97.25 | 636 | 8 |
| A | WebView2 | 7 | 1.155% | 0.636% | 100.15 | 0.013% | 0.000% | 108.65 | 492 | 24 |
| B | WebView2 | 7 | 0.017% | 0.087% | 107.58 | 0.009% | 0.000% | 99.52 | 407 | 2 |
| B | Skia | 1 | 0.068% | 0.036% | 88.69 | 0.017% | 0.000% | 88.94 | 651 | 18 |
| B | FemtoVG | 1 | 0.009% | 0.012% | 48.82 | 0.000% | 0.000% | 48.66 | 411 | 19 |

FemtoVG used about half the private memory of the current WebView2 inspection screen in these short runs. The full WebView2 window was larger and has additional features. CPU and GPU figures varied substantially, particularly for Skia and WebView2. Window visibility checks do not establish whether the desktop was unobscured. Repeat over longer sessions before making claims about battery life or gameplay.

Hiding after opening left about 49–51 MiB private in FemtoVG. A separate launch with `--hidden --benchmark` measured 30.04 MiB after four seconds, before opening the dashboard. The window appeared about 57 ms after requesting it. Both cases missed the 10 MiB tray target. Phase 1.2 introduced the separate native tray host.

### Redesigned dashboard

Two additional local FemtoVG runs used 15 seconds per state at the new default size (1060 × 700 logical pixels). The first build animated gauge changes on each reading. The revised build animates only the entrance and user interactions.

| Gauge motion | Dashboard CPU | Dashboard GPU | Dashboard MiB | Tray CPU | Tray GPU | Tray MiB |
|---|---:|---:|---:|---:|---:|---:|
| Each change | 0.689% | 0.330% | 54.88 | 0.009% | 0.000% | 56.42 |
| Entrance only | 0.000% | 0.036% | 51.50 | 0.009% | 0.000% | 54.45 |

The zero readings reflect counter resolution in short samples. These runs exclude active interaction, fan previews and gameplay. These older measurements retained the renderer while hidden.
