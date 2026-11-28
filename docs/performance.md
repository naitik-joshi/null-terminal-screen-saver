# Performance and release verification

The macOS benchmark ran optimized NULL v0.1.0 on an Apple M4 with macOS 27.2.1 and Rust 1.100.1. A Python harness drained the output from a real PTY and read frame timings from the running binary. CPU is the average share of one core. NULL memory is peak resident size. The p95 column reports the 95th percentile interval between frame starts, with intervals of 200 ms or more grouped together. Frame cadence measures the application and terminal transport.

## PTY measurements

Each case ran for four seconds at the requested frame-rate ceiling. Color mode switches to indexed on the two largest grids. Some scenes vary their layout and particles between runs.

| Scene | Grid | Target | Audio | Effective FPS | p95 interval | NULL CPU | Peak RSS |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| Rain | 80×24 | 15 | Off | 15.0 | 67.1 ms | 0.49% | 6.08 MiB |
| Rain | 80×24 | 30 | Off | 29.7 | 34.2 ms | 0.75% | 6.06 MiB |
| Rain | 80×24 | 60 | Off | 58.9 | 17.4 ms | 0.87% | 6.05 MiB |
| Rain | 120×36 | 15 | Off | 14.7 | 67.6 ms | 0.86% | 6.23 MiB |
| Rain | 120×36 | 30 | Off | 20.8 | 105.6 ms | 0.94% | 6.23 MiB |
| Rain | 120×36 | 60 | Off | 39.4 | 70.4 ms | 0.96% | 6.17 MiB |
| Rain | 180×54 | 15 | Off | 11.6 | 156.2 ms | 0.71% | 6.31 MiB |
| Rain | 180×54 | 30 | Off | 12.7 | ≥200 ms | 0.73% | 6.30 MiB |
| Rain | 180×54 | 60 | Off | 18.0 | 169.6 ms | 0.90% | 6.31 MiB |
| Identity | 120×36 | 60 | Off | 59.4 | 17.4 ms | 0.86% | 6.17 MiB |
| Spectrum | 120×36 | 60 | Off | 60.0 | 17.3 ms | 0.62% | 6.17 MiB |
| Dimension | 120×36 | 60 | Off | 41.5 | 44.6 ms | 1.05% | 6.28 MiB |
| Inferno | 120×36 | 60 | Off | 29.8 | 52.4 ms | 1.24% | 6.19 MiB |
| Hyperspace | 120×36 | 60 | Off | 24.6 | 70.9 ms | 1.13% | 6.27 MiB |
| Spectrum | 120×36 | 60 | On, fallback | 60.0 | 17.4 ms | 0.80% | 6.22 MiB |
| Spectrum | 180×54 | 60 | On, fallback | 60.0 | 17.5 ms | 1.10% | 6.38 MiB |
| Identity | 240×80 | 60 | Off | 58.7 | 17.3 ms | 1.20% | 6.53 MiB |
| Rain | 240×80 | 60 | Off | 25.5 | 139.4 ms | 0.82% | 6.52 MiB |
| Inferno | 240×80 | 60 | Off | 22.5 | 62.7 ms | 1.06% | 6.50 MiB |

Identity and Spectrum stayed close to the 60 FPS target. Dense scenes sometimes updated more slowly on large grids. The renderer keeps the output bounded so key input can still be processed.

## Visible terminal measurements

Ratty 0.4.2 on the same Mac used 57.8% of one CPU core and 174.9 MiB RSS while idle in the large window. The six-second runs below include Ratty's normal redraw overhead and one reported viewport transition per case. GPU utilization was not measured.

| Scene | Initial → final grid | Target | Effective FPS | p95 interval | NULL CPU | Ratty CPU | Ratty RSS |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rain | 188×54 → 266×80 | 15 | 13.5 | 109.5 ms | 0.43% | 64.3% | 170.5 MiB |
| Rain | 188×54 → 266×80 | 30 | 25.9 | 77.2 ms | 0.50% | 67.1% | 174.7 MiB |
| Rain | 188×54 → 266×80 | 60 | 39.3 | 88.3 ms | 0.60% | 67.0% | 169.0 MiB |
| Identity | 188×54 → 266×80 | 60 | 59.2 | 17.4 ms | 0.64% | 66.1% | 168.2 MiB |
| Inferno | 188×54 → 266×80 | 60 | 20.5 | 62.7 ms | 0.56% | 72.2% | 169.3 MiB |

[Ratty terminal emulator](https://github.com/orhun/ratty)

## Fullscreen regression

The original build blocked on a terminal write when the emulator stopped reading, which prevented the app from processing **Q**. The regression test starts Inferno at 208×70, leaves the PTY unread, sends several fullscreen-sized resizes up to 410×132, and quits while output is still stalled. It verifies exit within 1.35 seconds, the normal screen escape, and restoration of the original terminal attributes. A second case opens settings and quits after resizing Rain from 120×35 to 410×132.

On Unix, frame writes are nonblocking and the renderer retains at most one pending frame. It meters output, coalesces resize events, and drops stale frames during resize. At 8,000 cells or more, it uses a compact 256-color palette on truecolor terminals and sends fewer effects in dense scenes. The active grid centers inside viewports larger than 240×90. On Windows, the same output budget and viewport limits apply, with the native console's write behavior.

## Reproduce

```sh
cargo build --release --locked
python3 scripts/terminal_check.py
python3 scripts/benchmark.py --wide --out /tmp/null-bench.json
python3 scripts/benchmark.py --visible --wide --emulator-pid "$TERMINAL_PID" --out /tmp/null-emulator.json
```

Set `TERMINAL_PID` to the terminal emulator's process ID for visible measurements. The benchmark warms the visible terminal before sampling, forwards input, and follows viewport changes. Press **Q** or **Ctrl+C** to stop it. Start known playback before benchmarking real CAVA capture. The script records CAVA and combined process usage when it finds a live CAVA child.

## Platform checks

- Apple Silicon macOS built and ran the release, unit tests, and PTY checks.
- Intel macOS compiled a native x86-64 binary and ran the CLI under Rosetta.
- Linux ARM64 and x86-64 compiled and ran tests and release binaries in official Rust Docker images.
- Windows x86-64 linked a MinGW console release in Docker and passed a cross-target MSVC check. The Windows terminal and WASAPI runtime still need a live test.
- Both GitHub Actions workflows passed local validation with actionlint. The GitHub jobs are ready to run after the repository is published.

CAVA was absent on the M4. Audio-enabled benchmarks therefore measure the ambient fallback. Live playback, native CAVA resource use, and combined process cost remain unmeasured. The PTY test uses a controlled raw-output subprocess to exercise live and silent periods, clean shutdown, and temporary configuration cleanup. [Audio feasibility and setup](audio.md)
