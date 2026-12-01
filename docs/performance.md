# Performance and verification

Tests were run on the Apple Silicon M4 Mac. CPU percentages refer to one logical core. NULL generates states, writes VT transactions, and waits for the terminal emulator to consume them. Completion measures the final byte of a transaction. The emulator's actual presentation timing was unmeasured. Percentiles use monotonic timestamps and 0.1 ms histogram bins.

The current build has a separate [V5 Terminal.app report with direct launches, live music and matched ambient pairs](performance-v5.md). The measurements below are from V4 and earlier.

## V4 Terminal.app with music and pointer movement

The user ran the comparison in their normal Terminal.app at 211×49 with CAVA and real system playback. The controlled pair used Mocha in both builds and replayed the same pointer path. It collected 354 and 357 injected pointer events over the measured interval. Recorded input also includes any physical pointer movement. The test used a 4-second warm-up and 12 seconds per build.

| 211×49 Inferno | Previous release | Final build |
| --- | ---: | ---: |
| Generated frames/s | 59.8 | 60.0 |
| Completed draws/s | **16.1** | **54.6** |
| Generated states coalesced | 526 | 65 |
| Terminal traffic | 409.2 KiB/s | 358.1 KiB/s |
| NULL + CAVA CPU | 2.00% | 1.67% |
| Terminal.app CPU increase over idle | +39.67 pp | +41.81 pp |
| WindowServer CPU increase over idle | +15.78 pp | +11.93 pp |
| GPU samples across the desktop | 11–34% | 10–11% |

The new build's frame-generation p50/p95/p99 were **16.6/17.4/17.6 ms**. Its terminal-completion p50/p95/p99 were **16.8/33.0/39.6 ms**. The prior release did not record completion percentiles. Terminal.app sustains relatively high incremental CPU even with fewer bytes. The final run delivered many more changed frames, and its tail still includes visible-length gaps. The user's experience of 11–15 draws/s is consistent with the old controlled sample and the transport bottleneck. [Controlled native data](benchmarks/v4-terminal-fire-paired.json)

The initial ambient baseline measured +30.70 pp Terminal.app CPU for Rain and +36.98 pp for Inferno. Inferno generated 60.0 frames/s and completed 47.1. An earlier live sample without the final heat stabilization completed 24.8 Inferno draws/s with a 74.8 ms p99. The intermediate test received roughly twice the pointer input of its predecessor. Live Spectrum completed 60.0 draws/s in that run. The user's separate comparison felt smoother in Ghostty, while the 211×49 Terminal.app traces showed congestion even when generation was steady. These comparisons do not establish physical presentation FPS or system power.

[Ambient Terminal.app baseline](benchmarks/v4-terminal-before.json) · [Earlier live baseline](benchmarks/v4-terminal-live-before.json) · [Intermediate live follow-up](benchmarks/v4-terminal-live-after.json)

## Two-grid PTY results

Audio was off, with 3 seconds of warm-up and 8 seconds of recording. The last five columns are for 211×49, with intervals in milliseconds. Calm Identity and silent Spectrum reuse unchanged cells and therefore send fewer draws.

| Scene | 150×40 draws/s | 211×49 draws/s | Generated p50/p95/p99 | Draw p50/p95/p99 | KiB/s | NULL CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Identity | 53.4 | 54.7 | 16.6/17.6/18.4 | 16.6/18.1/33.6 | 12.0 | 0.38% |
| Rain | 60.1 | 60.1 | 16.6/17.7/18.4 | 16.6/17.7/18.4 | 68.8 | 0.75% |
| Inferno | 60.1 | 60.0 | 16.6/18.0/18.5 | 16.6/18.4/19.4 | 216.6 | 2.50% |
| Dimension | 60.0 | 60.0 | 16.6/18.2/18.5 | 16.6/18.4/19.9 | 435.5 | 3.25% |
| Spectrum | 21.2 | 28.2 | 16.6/18.2/18.6 | 33.3/50.0/67.3 | 9.9 | 0.38% |
| Orbit | 60.0 | 60.1 | 16.6/18.1/18.5 | 16.6/18.1/18.8 | 114.0 | 0.87% |
| Galaxy | 60.0 | 59.6 | 16.6/17.5/18.4 | 16.6/18.0/23.9 | 462.1 | 1.75% |
| Singularity | 60.1 | 60.1 | 16.6/17.4/17.5 | 16.6/17.4/17.5 | 28.8 | 0.75% |

The common scenes below used the same two sizes in both builds. Scene seeds vary across benchmark launches. The higher-resolution Dimension rendering increases traffic under this test. The new Galaxy is also a dense workload.

| Scene at 211×49 | KiB/s, prior → current | NULL CPU, prior → current |
| --- | ---: | ---: |
| Identity | 16.4 → 12.0 | 0.62% → 0.38% |
| Rain | 64.6 → 68.8 | 0.75% → 0.75% |
| Inferno | 439.7 → 216.6 | 2.00% → 2.50% |
| Dimension | 276.9 → 435.5 | 1.62% → 3.25% |
| Spectrum | 9.9 → 9.9 | 0.37% → 0.38% |

The measured NULL RSS across the 16 final cases was 5.14–7.09 MiB. A controlled, audio-off Mocha pointer sweep at 211×49 reduced Inferno from **567.0 to 289.4 KiB/s** and **3.58% to 2.92% CPU**. Eco completed 15.0 draws/s at 167.2 KiB/s and 0.71% CPU. Balanced completed 30.0 draws/s at 227.1 KiB/s and 1.28% CPU under that pointer workload.

[Prior PTY runs](benchmarks/v4-before.json) · [Final PTY runs](benchmarks/v4-final.json) · [Pointer sweep](benchmarks/v4-fire-pointer.json) · [Eco and Balanced](benchmarks/v4-eco-balanced.json)

## What changed and what remains

The scheduler advances on monotonic deadlines. It skips overdue presentation slots instead of producing a backlog of catch-up frames. Input and overlay redraws use the current simulation instant. The renderer keeps a coherent transaction in flight and skips unchanged rows. Two-color blocks can swap foreground and background when the resulting cells are visually equivalent. Fully filled blocks keep the existing background or reuse a background fill when cheaper. Inferno preserves its 36 Hz heat simulation, interpolation, and pointer turbulence. A small hysteresis stops each half-cell crossing the same color boundary repeatedly. The pointer vicinity keeps tighter thresholds and the effect eases out after inactivity.

Terminal.app was tested at 211×49. The 150×40 results were captured through a headless PTY. No high-speed monitor recording or attributable watt measurement was collected. The recorded GPU and WindowServer samples include other desktop activity. A separate macOS thermal-pressure snapshot on AC reported nominal. Raw values and idle baselines are retained for follow-up. Terminal.app's synchronous-update capability remains disabled through normal feature detection.

## Audio and release checks

Native Spectrum and Inferno were verified in the authorized Terminal.app. Installed CAVA was also tested in all eight scenes with synthetic PCM at 211×49 through a private FIFO. NULL and CAVA combined measured 2.00–5.20% CPU and 11.64–15.17 MiB RSS where both counters were sampled. The captures of all five Spectrum styles use deterministic synthetic frequency bands. [Audio setup and manual verification](audio.md) · [Offline audio results](benchmarks/v4-offline-audio.json)

The Apple Silicon executable is 1.54 MiB and its verified archive is 746 KiB. Formatting, Clippy with warnings denied, 34 unit tests, eight-scene PTY regression tests, and compile checks for Intel macOS, Linux ARM64, and Windows x86-64 passed. The regression suite covers resize and restoration under backpressure, settings persistence and confirmation, next/previous variants, and audio cleanup.

## Reproduce

```sh
cargo build --release --locked
python3 scripts/terminal_check.py
python3 scripts/benchmark.py --visible --audio --gpu --pointer-sweep --theme mocha \
  --grid 211x49 --scene inferno --fps 60 --seconds 12 --warmup 4
```

Start that benchmark in the terminal that already has CAVA recording permission. Keep the window stable. The pointer sweep is deterministic. Leave the physical mouse still for a tighter comparison. Add `--before /path/to/old/null` to compare with a prior build. The printed summary shows generated frames and complete draws separately.
