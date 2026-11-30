# Performance and release validation

The measurements use Apple Silicon M4, macOS 27.2.1 and optimized Rust 1.100.1 builds. CPU is the percentage of one logical core. RSS is the end-of-sample resident size. Traffic comes from bytes read from the actual PTY. Completed draws measure the terminal stream. The display presentation rate depends on the emulator and was not measured here.

## Four-grid comparison

Audio and weather were off. Both builds used truecolor and a 60 FPS setting. The prior release was sampled for 5 seconds after 2 seconds of warm-up. The current release was sampled for 8 seconds after 3 seconds of warm-up. The table shows completed whole-frame draws per second.

| Scene | 104×32 | 150×40 | 180×54 | 211×49 |
| --- | ---: | ---: | ---: | ---: |
| Identity | 32.3 → 48.7 | 35.4 → 56.4 | 36.2 → 57.6 | 36.2 → 59.1 |
| Rain | 40.2 → 59.8 | 40.2 → 60.1 | 10.5 → 60.1 | 5.8 → 60.1 |
| Spectrum | 10.3 → 15.8 | 14.8 → 21.2 | 17.7 → 24.5 | 20.6 → 28.2 |
| Dimension | 53.0 → 60.1 | 17.7 → 60.0 | 0.0 → 60.0 | 0.0 → 60.0 |
| Inferno | 30.0 → 60.0 | 10.4 → 60.0 | 0.0 → 60.0 | 0.0 → 60.0 |
| Hyperspace | 60.2 → 60.1 | 23.4 → 60.1 | 0.0 → 60.1 | 0.0 → 60.1 |

A prior result of zero whole draws means the old build sent partial row batches. The new renderer records zero partial row batches in all 24 cases. It generates approximately 60 frames/s in every case. Static cells account for the lower draw counts in silent Spectrum and some Identity samples. There is no need for another write when a composed state is unchanged. Small readings above 60 reflect the boundaries of the application statistics window.

| 211×49 | Generated/s | Completed/s | p95 interval | KiB/s | CPU | RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Identity | 60.0 | 59.1 | 18.2 ms | 18.8 | 1.00% | 6.67 MiB |
| Rain | 60.0 | 60.1 | 18.1 ms | 64.2 | 0.75% | 6.58 MiB |
| Spectrum | 60.0 | 28.2 | 17.8 ms | 9.9 | 0.37% | 6.56 MiB |
| Dimension | 60.0 | 60.0 | 18.0 ms | 277.8 | 3.00% | 6.95 MiB |
| Inferno | 60.0 | 60.0 | 18.0 ms | 440.7 | 3.25% | 6.70 MiB |
| Hyperspace | 60.0 | 60.1 | 16.9 ms | 109.3 | 1.37% | 6.69 MiB |

The raw files include before-and-after CPU, RSS, bytes, generated frames, skipped draws, coalesced states, zero-progress writes, row batches, and p95 intervals at each size. No renderer caps due to scene selection remain. [Previous release](benchmarks/v3-pty-before.json) · [Current release](benchmarks/v3-pty-after.json)

## Sustained and visible examples

A matched 32-second Inferno run at 211×49 followed a 7-second warm-up per case. The prior build sent about 20 partial batches/s and completed zero whole draws/s. The new build completed 60.0 whole draws/s, with a 17.2 ms p95 generation interval. The cost rose from 60.0 to 449.0 KiB/s and from 0.81% to 2.62% NULL CPU. The current release used 5.30 MiB RSS in that run. [Sustained PTY comparison](benchmarks/v3-inferno-sustained.json)

A visible 30-second Ghostty run at 211×49 completed 59.3 terminal draws/s and used 2.80% NULL CPU. WindowServer moved from 30.84% idle to 30.32% during the workload. Whole-device GPU snapshots ranged from 0–34% idle and 14–37% active. The process sample captured Ghostty's 6.43% idle CPU but omitted its active process counter. These GPU and WindowServer readings include the rest of the desktop. Terminal.app's actual maximized result and hardware display FPS remain open. [Visible sample](benchmarks/v3-ghostty-sustained.json)

A second visible run used a matched 14-second before-and-after comparison. Ghostty's idle process used 0.71% CPU, compared with 5.64% for the prior fire and 17.13% for the new fire. NULL plus incremental emulator CPU was about **19.0 percentage points** for the new fire. Complete draws improved from zero to 58.6/s. The measured desktop had a further 26.85-point WindowServer increase in this sample. The earlier 30-second visible sample showed a much higher idle WindowServer load and no increase during fire, so the compositor and GPU costs need a controlled Terminal.app follow-up before attributing a sustained overhead to NULL. [Matched visible comparison](benchmarks/v3-ghostty-paired.json)

At 104×32, stock cacafire in its ncurses driver used 25.79% CPU and sent 1,542 KiB/s. NULL’s Inferno used 1.20% CPU and sent 131.6 KiB/s while completing about 60 draws/s. These samples compare process and transport cost for the installed versions and their different visual effects. The benchmark cannot count cacafire's actual displayed frames. [Fire comparison](benchmarks/v3-legacy.json)

The Mac reported nominal thermal pressure and no recorded thermal warning in a spot check on AC power. No attributable energy or watt measurements were available. Additional CPU used by the emulator matters for sustained battery use.

Economy settings also reduced traffic in the 211×49 fire test. Eco completed about 15 draws/s at 260 KiB/s and 1.71% NULL CPU. Balanced completed about 30 draws/s at 353 KiB/s and 2.28% CPU. [Eco and Balanced samples](benchmarks/v3-power-modes.json)

A two-second weather latency fixture preserved 60.0 generated frames/s with no coalescing. Identity's p95 interval was 17.4 ms with weather off and 17.3 ms with the fixture on. [Weather pacing samples](benchmarks/v3-weather-pacing.json)

## What changed

The renderer keeps one complete transaction in flight and coalesces unsent states. It caches color commands, merges foreground and background SGR when both change, combines nearby changed spans by byte cost, and erases long blank suffixes with one command. It resumes promptly after short writes on macOS. A viewport-scaled token bucket allows more headroom under healthy throughput and backs off after repeated zero-progress writes. The byte cap remains finite at 256 KiB/s to 2 MiB/s. Ordinary ANSI is used without synchronized-update support.

Effects can update at independent rates within the presentation interval. Inferno advances a 36 Hz heat field and interpolates between states. Spectrum smooths CAVA's 30 Hz bands and stores at most 72 waterfall samples. Balanced 30 FPS, Eco 15 FPS and Adaptive remain available.

## Verification checklist

- [x] Six scenes, automatic cycling, object and style selection, optional overlays, pause, identity and keyboard settings.
- [x] Twelve palettes including the four Catppuccin flavors. Tests compare audio-driven and quiet output in each scene and palette.
- [x] Settings reset requires Ctrl+R and confirmation. Unit and terminal tests cover migration, saving, cancellation and reset.
- [x] Fullscreen resize and restoration under stalled output, Ctrl+C and SIGTERM.
- [x] Weather off by default, explicit saved opt-in, stale and fresh cache behavior, and a live Open-Meteo check for a temporary London configuration. The Apple Silicon battery readout was verified.
- [x] macOS ARM64 release, Linux ARM64, Windows x86-64 MSVC and Intel macOS compile checks.
- [ ] Sustained measurement in maximized Terminal.app, actual display presentation timing, native hardware playback across all six scenes, and power attributable to NULL.

The user's Terminal.app test confirmed native Core Audio Tap playback in Spectrum after granting System Audio Recording Only. The automation runner does not share that permission. The local checks use installed CAVA over a private FIFO and separate deterministic audio fixtures, including silence and cleanup tests. [Audio validation](audio.md)

The offline six-scene audio run used Homebrew CAVA on synthetic PCM at 211×49, with 3 seconds of warm-up and 5 seconds per scene. NULL and CAVA together used 0.80–4.99% CPU and 11.66–15.22 MiB RSS. Active Spectrum completed 58.2 terminal draws/s. The result measures FFT, transport and rendering overhead from a fixture source. [Offline audio measurement](benchmarks/v3-offline-audio.json)

The final Apple Silicon executable is 1.46 MiB and the verified archive is 716 KiB. Build caches are outside the distribution archive and excluded from Git. Formatting, Clippy with warnings denied, 28 unit tests and the terminal regression suite passed.

## Reproduce

```sh
cargo build --release --locked
python3 scripts/terminal_check.py
python3 scripts/benchmark.py --grid 211x49 --fps 60 --seconds 15 --warmup 5
python3 scripts/benchmark.py --visible --gpu --fps 60 --seconds 15 --warmup 5
```

Without `--grid`, a visible run uses the tty's measured dimensions. Maximize the window before sampling and keep it stable during the run. Use repeated `--scene` arguments for all six scenes and `--before /path/to/previous/null` for a matched comparison. The visible harness displays an idle status line before the scenes.
