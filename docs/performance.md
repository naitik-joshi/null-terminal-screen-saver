# Performance and release verification

Measurements use Apple Silicon M4, macOS 27.2.1, and optimized builds with Rust 1.100.1. CPU is the share of one core. Resident sizes are end-of-sample readings. KiB/s comes from bytes read from the PTY during the sample. The application reports scene updates and completed VT draws separately. A VT draw reaches the terminal's input stream. The emulator controls when the display presents it.

## Terminal comparison

All three emulators used an 80×24 PTY with indexed color, audio off, and a 60 FPS ceiling. Each case had 4 seconds of warm-up and 12 seconds of measurement. NULL ran first in the user's existing Terminal.app tab. The temporary Ghostty 1.4.0 and Ratty 0.4.2 windows used Menlo at 12 pt. Terminal.app retained the user's visual settings. CPU and RSS are for the whole emulator process.

| Terminal | Idle CPU / RSS | Identity CPU increase | Rain CPU increase | Inferno CPU increase |
| --- | ---: | ---: | ---: | ---: |
| Terminal.app, prototype | 10.23% / 133.6 MiB | +13.49 pp | +12.38 pp | +5.08 pp |
| Ghostty, prototype → overhaul | 0.17% / 106.0 MiB | +3.17 → +3.16 pp | +4.67 → +4.00 pp | +3.33 → +3.83 pp |
| Ratty, prototype → overhaul | 14.23% / 141.0 MiB | +6.97 → +38.69 pp | +35.87 → +19.30 pp | +53.16 → +22.37 pp |

The 80×24 samples put the core NULL process between 0.17% and 0.75% CPU. Ghostty used 3.33–4.16% with the new scenes, with resident sizes of 91.7–96.6 MiB. Ratty used 33.54–52.92% CPU and 120.9–124.5 MiB. A separate Ghostty prototype Identity sample also measured low incremental load (+3.00 pp). Ratty's throughput fell in all three scenes, yet its Identity CPU increased in this run. Repeat the comparison before attributing the Identity result to the renderer. Keep the existing terminal for everyday use. Ghostty is an optional comparison if extended sessions still feel warm.

WindowServer and GPU readings cover the whole desktop. WindowServer idle ranged from 32.20% to 41.79% CPU across these runs. GPU snapshots ranged from 63–81%. The largest WindowServer drop occurred during a Terminal.app Inferno sample, while the emulator itself did more work. Desktop activity, focus, and the time of each run can affect both readings. These samples identify emulator work and transport congestion as material costs. They do not isolate heat or power attributable to NULL. Watt readings would require a separately authorized power capture. The Terminal.app overhaul sample is pending, so the table includes the supplied prototype run for that app.

[Terminal.app prototype data](benchmarks/terminal-before.json) · [Ghostty paired data](benchmarks/ghostty-pair.json) · [Ratty paired data](benchmarks/ratty-pair.json)

## Frame pacing and terminal traffic

The renderer can advance a scene while an earlier write drains. It keeps the latest state and preserves the rest of any partially sent VT sequence. It compares effective color keys, merges short affordable spans, and chooses cursor escapes by byte cost. Supported emulators receive synchronized updates. Under backpressure, the Unix writer lowers its rate and recovers after successful writes. It limits the configured rate to 96 KiB/s for smaller grids and 60 KiB/s at 8,000 cells and above. A reusable token bucket permits a short startup burst. The 400×144 safety limit centers the active canvas on very large viewports.

The scene ceiling is 36 updates/s for Identity, 40 for Rain, 30 for Inferno, and 24 for silent Spectrum. The other modes may generate 60 updates/s. With 15 or 30 FPS selected, all scenes respect the lower ceiling. Static rows and quantized color changes require no output. On large grids, a dense draw can yield after a bounded batch of complete rows and continue with the latest scene state. This trades perfectly simultaneous whole-canvas motion for fresher updates in each band of rows. Help and settings can still redraw the entire panel.

### Before and after at two grid sizes

| Grid / scene | PTY KiB/s, before → after | Generated updates/s, before → after | NULL CPU, before → after |
| --- | ---: | ---: | ---: |
| 104×32 Identity | 8.90 → 6.56 | 59.9 → 36.0 | 0.33% → 0.20% |
| 104×32 Rain | 51.03 → 29.98 | 58.9 → 40.0 | 0.33% → 0.30% |
| 104×32 Inferno | 96.08 → 97.11 | 28.1 → 29.8 | 0.50% → 0.50% |
| 180×54 Identity | 13.03 → 12.94 | 59.8 → 36.0 | 0.25% → 0.40% |
| 180×54 Rain | 50.01 → 55.75 | 49.9 → 40.0 | 0.58% → 0.50% |
| 180×54 Inferno | 60.03 → 60.04 | 18.5 → 30.0 | 0.50% → 0.70% |

The 104×32 grid used truecolor for both builds. At 180×54 the prototype chose indexed color automatically, while the overhaul kept truecolor. The indexed sustained Rain run below holds that variable fixed. The representative grid runs used 4 seconds of warm-up and 10–12 seconds of measurement.

### Final large-grid transport

| 180×54, truecolor | Scene updates/s | Full draws/s | Partial batches/s | PTY KiB/s | NULL CPU | NULL RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Identity | 36.0 | 35.4 | 0.0 | 12.94 | 0.40% | 5.08 MiB |
| Rain | 40.0 | 40.1 | 0.0 | 55.75 | 0.50% | 6.30 MiB |
| Spectrum | 24.0 | 17.6 | 0.0 | 4.43 | 0.10% | 4.98 MiB |
| Dimension | 60.0 | 0.0 | 18.7 | 60.06 | 1.00% | 5.16 MiB |
| Inferno | 30.0 | 0.0 | 19.9 | 60.04 | 0.70% | 5.03 MiB |
| Hyperspace | 60.0 | 0.0 | 18.6 | 60.02 | 1.00% | 6.30 MiB |

At 104×32, Dimension and Hyperspace completed 56.4 and 60.1 VT draws/s respectively. At 180×54, their larger truecolor diffs and Inferno hit the bandwidth limit. The partial batches update successive groups of rows roughly 19–20 times per second. A given row updates less often, and these scenes did not complete a coherent whole-frame draw during the samples. Inferno before the bounded batches completed about 3.3 full draws per second at the same cap. The JSON records generated, unchanged, coalesced, and completed work plus stalls and p95 scene intervals.

[Prototype PTY data](benchmarks/pty-before.json) · [Standard-grid overhaul](benchmarks/pty-standard.json) · [Large-grid overhaul](benchmarks/pty-large.json)

### Rain by frame-rate mode

| 80×24 indexed, 10 s samples | Prototype PTY | Overhaul PTY | Overhaul update rate | Overhaul CPU |
| --- | ---: | ---: | ---: | ---: |
| 15 FPS | 24.21 KiB/s | 16.85 KiB/s | 15.0/s | 0.10% |
| 30 FPS | 28.01 KiB/s | 17.63 KiB/s | 30.0/s | 0.20% |
| 60 FPS | 28.31 KiB/s | 17.29 KiB/s | 39.8/s | 0.20% |

The matched 45-second Rain run at 180×54 indexed dropped from 44.57 to 36.36 KiB/s and from 0.49% to 0.40% NULL CPU, with 8 seconds of warm-up. The prototype generated 57.2 updates/s and the overhaul 40.0. The overhaul completed about 40 full draws/s. Scene seeds vary between launches, which can change traffic.

In separate 80×24 PTY runs, `cmatrix -u 3` sent 49.20 KiB/s at 0.83% CPU and cacafire's ncurses driver sent 852.17 KiB/s at 7.49% CPU. These are application and traffic measurements for their stock effects at that size. No cadence or display power readings were taken for either.

[Rate measurements](benchmarks/rates.json) · [Sustained Rain sample](benchmarks/rain-sustained.json) · [Legacy visuals](benchmarks/legacy.json)

## Startup and fullscreen regression

The visible harness keeps the terminal idle during its separate baseline sample. It now displays a small status line during that warm-up and measurement. Sampled release draws at 60 FPS generally reach the PTY in 4–22 ms. This measures the first position command in the PTY stream, so it excludes the emulator's display latency. Two launches took 446 ms and 588 ms. The raw data retains both outliers. In a separate repeat test, 18 direct launches at 180×54 and 15 FPS reached the PTY in 3.2–6.2 ms.

The fullscreen test starts Inferno at 208×70, leaves its PTY unread, resizes up to 410×132, and sends **Q** while output is still stalled. It checks that the program exits within 1.35 seconds and restores the original terminal attributes. The suite also checks a resize into settings, Ctrl+C, SIGTERM, and subprocess cleanup.

## Audio

Homebrew CAVA 1.0.0 processed generated PCM through a private FIFO, and NULL exercised 32-band FFT input. At 104×32, the quiet Spectrum sample used 0.10% NULL CPU. The offline FFT test used 0.36% in NULL and 0.79% in CAVA, for a combined 1.14% CPU and 11.41 MiB RSS. It completed about 54.6 VT draws/s while generating 60 scene updates/s. This test covered FFT and transport overhead. Core Audio tap capture and its incremental energy remain unmeasured. The approval check blocked the playback probe because a tap can request macOS System Audio Recording permission. [Raw offline sample](benchmarks/cava-offline.json) · [Audio verification and permissions](audio.md)

## Build storage and validation

| Generated storage | Before cleanup | After cleanup |
| --- | ---: | ---: |
| Native debug artifacts | 511 MiB | Removed |
| Linux ARM64 and x86-64 artifacts | 30 + 30 MiB | Removed |
| Intel macOS artifacts | 74 MiB | Removed |
| Windows MSVC artifacts | 62 MiB | Removed |
| Native release build and dependencies | 220 MiB | 220 MiB |
| Total `target/` | 926 MiB | 220 MiB |

Debug build products used 418 MiB and debug incremental data used 85 MiB. Cached native release intermediates use most of the remaining 220 MiB. The stripped Apple Silicon executable is 1.27 MiB and the distribution archive is 621 KiB. The archive contains the binary, a short install guide, and both licenses. Its SHA-256 checksum and extracted binary were verified. Git excludes build and distribution output and Python bytecode.

This revision passed 19 unit tests, Clippy with warnings denied, formatting verification, a native Apple Silicon release build, and the terminal regression suite. Linux ARM64 and Windows x86-64 MSVC passed compile checks. Native Windows rendering and Linux and Windows playback still need runtime checks. The existing Actions matrix builds natively for Apple Silicon and Intel macOS, ARM64 and x86-64 Linux, and x86-64 Windows.

## Reproduce

```sh
cargo build --release --locked
python3 scripts/terminal_check.py
python3 scripts/benchmark.py --grid 104x32 --grid 180x54 --fps 60 --seconds 12 --warmup 4
python3 scripts/benchmark.py --visible --gpu --indexed --grid 80x24 --fps 60 --seconds 12 --warmup 4
```

The visible benchmark detects the emulator where possible. `--emulator-pid` can identify it explicitly. Use a stable window at least as large as the test grid, and give the idle sample time to complete. Add `--before /path/to/prototype/null` to compare builds in one window. Use `--scene rain` and a longer sample interval to isolate sustained behavior. Press **Q** or **Ctrl+C** to end the run. [Prototype PTY data](benchmarks/pty-before.json)
