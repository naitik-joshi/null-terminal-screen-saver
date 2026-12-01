# V5 on macOS Terminal.app

All measurements below used the Apple Silicon M4 and Mocha Dark with the large clock and FPS display enabled. The visible benchmark used its own window and temporary configuration. The native program reported TrueColor and ordinary ANSI output. The first direct launch inherited `NO_COLOR` from the automation host. Those plain-colour results were discarded from the release tables. The harness now removes that variable for the controlled comparison and records the detected terminal capabilities.

## Direct launches with music at 150×40

NULL inherited Terminal.app’s actual TTY. CAVA captured system playback through the Core Audio tap. Each scene ran for eight measured seconds after a three-second warm-up. Rain's final follow-up used fourteen seconds after four seconds of warm-up. Audio frames count generated frames above the shared activity threshold. Spectrum used the factory Ribbon style.

| Scene | Generated/s | Completed/s | Audio frames | KiB/s | Draw p50 / p95 / p99 ms | NULL + CAVA CPU % | Terminal ΔCPU pp |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Identity | 60.0 | 60.0 | 484/484 | 157.8 | 16.6 / 21.0 / 41.6 | 2.00 | +36.5 |
| Rain | 60.0 | 55.5 | 843/843 | 203.7 | 16.6 / 31.8 / 40.6 | 1.79 | +38.1 |
| Inferno | 60.0 | 60.1 | 483/483 | 181.9 | 16.6 / 30.2 / 39.0 | 1.62 | +38.6 |
| Dimension | 60.0 | 60.1 | 484/484 | 78.6 | 16.6 / 17.5 / 18.1 | 4.00 | +30.4 |
| Spectrum | 60.0 | 60.1 | 485/485 | 65.4 | 16.6 / 17.4 / 17.8 | 3.00 | +15.0 |
| Orbit | 60.0 | 53.8 | 485/485 | 192.5 | 16.6 / 47.9 / 57.8 | 3.50 | +31.0 |
| Galaxy | 60.0 | 60.1 | 483/483 | 187.4 | 16.6 / 30.6 / 39.1 | 2.12 | +38.0 |
| Singularity | 60.0 | 60.1 | 461/461 | 84.8 | 16.6 / 17.4 / 18.9 | 1.87 | +38.4 |

CPU uses one logical core as 100%. Terminal CPU is the increase over that window’s idle baseline. WindowServer and GPU counters cover the whole desktop and varied even between idle samples. Some WindowServer deltas were negative. Completed draws count fully delivered screen changes. Idle frames can be skipped, and a rate around 60.1 reflects a boundary frame in a short sample. Physical display presentation, attributable watts and chassis temperature were unmeasured. A `pmset -g therm` snapshot reported no recorded thermal or performance warning.

[Direct playback samples](benchmarks/v5-direct-live.json) · [Rain follow-up](benchmarks/v5-rain-polish.json)

## Direct ambient pairs at 211×49

Each pair used the preserved V4 executable and V5 in the same window, ten seconds per build after four seconds of warm-up. Both targeted 60 Hz. V4 could emit additional off-deadline clock updates. V5 folds those updates into the next scheduled frame while playing. The captures used the normal randomized startup seeds.

| Scene | KiB/s | Completed/s | Draw p95 ms | Draw p99 ms | App CPU % | Terminal ΔCPU pp |
| --- | --- | --- | --- | --- | --- | --- |
| Dimension | 336.3 → 57.7 | 40.0 → 60.1 | 47.3 → 17.3 | 50.8 → 17.8 | 2.6 → 2.8 | 38.2 → 38.0 |
| Galaxy | 333.2 → 135.9 | 22.8 → 60.1 | 52.1 → 17.7 | 54.2 → 19.3 | 1.1 → 1.0 | 39.7 → 38.7 |
| Singularity | 29.5 → 63.1 | 61.0 → 60.1 | 17.3 → 17.2 | 17.5 → 17.7 | 1.0 → 0.6 | 38.3 → 38.7 |
| Inferno | 254.9 → 255.6 | 61.0 → 60.1 | 38.8 → 38.7 | 39.5 → 39.7 | 1.0 → 0.9 | 39.0 → 38.3 |

The connected Dimension mesh removes sample holes. The galaxy samples a cached spiral texture, and Singularity caches the projected emission of the disk. Inferno retains the V4 heat simulation and mouse response. [Direct paired samples](benchmarks/v5-direct-pairs.json)

## Dense music and mouse input

In the 211×49 Inferno pair, the visible PTY harness replayed the same pointer path against V4 and V5. It forwarded each terminal stream to Terminal.app, which adds an extra pipe, reader and writer compared with a direct launch. Each build received 417 generated pointer events during fourteen measured seconds. System playback was active on all 843 generated frames in both builds.

| Build | Generated/s | Completed/s | Draw p50 / p95 / p99 ms | KiB/s | NULL + CAVA CPU % | Terminal ΔCPU pp | WindowServer ΔCPU pp |
| --- | --- | --- | --- | --- | --- | --- | --- |
| before | 60.0 | 46.4 | 17.8 / 40.8 / 50.5 | 372.6 | 1.93 | +38.2 | +4.0 |
| current | 60.0 | 49.5 | 17.2 / 38.0 / 46.3 | 385.2 | 1.93 | +38.3 | +3.1 |

Both builds generated smooth deadlines while terminal delivery stalled. The final pair improved the long draw intervals, while an earlier eight-second pair had a lower mean completion rate on the candidate. These samples do not establish a repeatable fullscreen 60 Hz or energy improvement for Inferno. Live music changes between sequential runs. [Final pointer pair](benchmarks/v5-fire-live-final.json) · [Earlier pair](benchmarks/v5-fire-music.json) · [Pointer with silence](benchmarks/v5-terminal-large.json)

## Terrain and Rain polish

The five Spectrum styles each registered live system audio at 211×49. A separate paired direct launch compared the earlier coloured Terrain contours with the final live crest and moving shaded history. Rain's comparison used the denser V5 field on both sides; the final version concentrates audio highlights near stream heads and keeps the trailing colours stable.

| Scene | KiB/s | Completed/s | Draw p95 ms | Draw p99 ms | App CPU % | Terminal ΔCPU pp |
| --- | --- | --- | --- | --- | --- | --- |
| Spectrum | 324.9 → 337.7 | 60.1 → 31.2 | 38.6 → 48.8 | 39.9 → 51.6 | 1.9 → 1.8 | 39.6 → 38.8 |

| Scene | KiB/s | Completed/s | Draw p95 ms | Draw p99 ms | App CPU % | Terminal ΔCPU pp |
| --- | --- | --- | --- | --- | --- | --- |
| Rain | 208.4 → 203.7 | 13.5 → 55.5 | 89.6 → 31.8 | 95.2 → 40.6 | 1.1 → 1.0 | 37.3 → 38.1 |

[Spectrum style checks](benchmarks/v5-live-styles.json) · [Final Terrain music pair](benchmarks/v5-terrain-polish.json)

## Equivalent native paints

A synthetic paint loop redrew 144×34 cells inside a 150×40 Terminal.app window. It used eight-second cases in forward and reverse order. At approximately 60 transmitted paints/s, background spaces used 695 KiB/s and 41.6–43.1% Terminal CPU. Full blocks used about 1,268 KiB/s and 45.0–46.7%. Same-colour half blocks used about 1,590 KiB/s and 41.1–48.5%. Explicitly repositioning before each eight-cell run raised space traffic to 981 KiB/s and Terminal CPU to 43.5–44.2%. Idle Terminal CPU ranged from 0.0 to 0.9%. Paint area and glyph choice matter alongside byte count. [Raw paint trials](benchmarks/v5-terminal-cost.json)

To repeat the native pair, open the intended window at the desired grid size and run the following from the checkout. Omit `--before` for a single build.

```sh
python3 scripts/direct_benchmark.py --scene inferno --scene galaxy --before /path/to/baseline/null --gpu --out /tmp/null-direct.json
```

## Curation and release checks

Terrain stays selectable and in the showcase. The shaded relief makes the current spectrum easy to pick out, at the cost of fewer completed draws under fullscreen music playback. The 20–30% incremental CPU target remains unmet in several full-colour runs.

The native Apple Silicon release passed formatting, Clippy, 40 Rust tests, PTY restoration and fullscreen backpressure checks, settings save/reset checks, CAVA cleanup, and the two-tone CAVA FIFO test. Intel macOS, ARM64 Linux and x86-64 Windows passed compiler checks. Only Apple Silicon was packaged and run locally. The release archive includes the binary, installation notes and licences.
