# V6 performance and validation

Measurements used Apple Silicon MacBook Air M4 and Terminal.app in TrueColor. Synchronized updates were unavailable. V5 was copied before editing from the tested `14ca8c1` build and checked against SHA-256 `7a699662a8e7a2175b73b5883632d1e5e5814e6ac171fe70b8285ead8522376d`.

## Motion and terminal throughput

The visible PTY comparison used 4 seconds of warm-up and 9 measured seconds per pass. Both versions used Mocha Dark at 60 FPS with the same grid and pointer path. Audio rows labeled **fixture** used repeatable 32-band input through the CAVA parser. Procedural scene seeds differed across launches. Draws count finished terminal write transactions. The display’s presentation rate was outside this measurement.

| Workload | Grid | Completed draws/s | Draw p50 / p95 / p99 ms | PTY KiB/s | NULL CPU % |
| --- | --- | ---: | ---: | ---: | ---: |
| Rain + pointer, quiet | 211×49 | 60.0 → 60.0 | 16.6 / 30.2 / 32.1 → 16.6 / 19.8 / 31.4 | 178.7 → 134.5 | 0.67 → 0.56 |
| Rain + pointer, fixture | 211×49 | 20.3 → 55.1 | 49.0 / 66.4 / 81.0 → 17.1 / 32.2 / 39.8 | 347.4 → 359.3 | 1.11 → 1.11 |
| Rain + pointer, fixture | 150×40 | 24.0 → 28.9 | 43.9 / 66.3 / 69.3 → 33.4 / 55.6 / 67.8 | 232.0 → 225.0 | 0.78 → 0.89 |
| Inferno + pointer, fixture | 211×49 | 32.2 → 31.1 | 31.4 / 54.1 / 62.7 → 32.0 / 54.6 / 62.1 | 350.3 → 346.7 | 1.22 → 1.33 |
| Terrain, fixture | 211×49 | 41.0 → 52.3 | 22.9 / 35.8 / 44.1 → 18.6 / 31.9 / 35.7 | 338.5 → 341.7 | 1.00 → 1.11 |
| Singularity camera sweep, quiet | 211×49 | 60.0 → 54.3 | 16.6 / 33.1 / 42.6 → 17.2 / 39.2 / 43.2 | 174.5 → 315.0 | 2.22 → 1.78 |

Generation stayed close to 60/s. Typical generated frame p50/p95/p99 were 16.6/17–18.5/17.3–18.6 ms. Rain’s full-size fixture run coalesced 359 → 44 frames and Terrain’s 172 → 69. Inferno’s measured cadence was similar and its simulation and shading were preserved. The more inclined Singularity camera exposes a larger gas field, raising traffic and sometimes dropping draws. NULL’s sampled RSS was 5.8–7.1 MiB for V6 in this matrix. [Quiet pointer tests](benchmarks/v6-terminal-camera.json) · [211×49 audio fixture and pointer](benchmarks/v6-terminal-pointer.json) · [150×40 Rain](benchmarks/v6-terminal-rain-150.json) · [Terrain](benchmarks/v6-terminal-terrain.json)

The table captures the rendering pass immediately before the terminal-close fix. A second matched run used the exact packaged build. At 211×49, Rain with pointer and fixture audio improved from 23.7 to 27.3 completed draws/s while p99 draw spacing improved from 67.3 to 64.9 ms. At 150×40, Rain improved from 20.0 to 42.4 completed draws/s and p99 fell from 77.3 to 61.4 ms. Terrain improved from 45.4 to 57.9 completed draws/s at 211×49. Inferno changed from 33.2 to 30.7 completed draws/s. The Singularity camera sweep reached 58.3 completed draws/s with 329.8 KiB/s of traffic. The Rain improvement varied across runs and remains below 60 under this workload. [Packaged build pointer tests](benchmarks/v6-terminal-release-pointer.json) · [Packaged build Rain at 150×40](benchmarks/v6-terminal-release-rain-150.json) · [Packaged build Terrain](benchmarks/v6-terminal-release-terrain.json) · [Packaged build camera sweep](benchmarks/v6-terminal-release-camera.json)

Terminal.app’s CPU increment over its preceding idle sample ranged from about +5 to +19 percentage points across the V6 pointer and Terrain rows. Idle Terminal.app itself varied between runs. WindowServer and GPU activity were system-wide and varied during the idle samples too. No thermal warning was recorded by `pmset -g therm`. These short comparisons establish draw-cadence and traffic differences. Attributable watts and sustained heating remain unmeasured.

## Quiet Spectrum

Each composition is cached once the band envelopes and Terrain history settle. The terminal receives changes from information overlays such as the clock and draw counter. The direct 150×40 samples dropped from about 22 completed draws/s and 7.3 KiB/s with V5 to about 1–2 draws/s and 0.1 KiB/s with V6. The packaged build repeated this for Ribbon at 150×40, falling from 22.45 to 1.75 draws/s and from 7.23 to 0.09 KiB/s. A gap around one second between draws is expected with the seconds clock on. V6’s interval histogram keeps long gaps visible and reports missing percentiles as null when fewer than two timed draws finish. [Raw direct samples](benchmarks/v6-terminal-rest.json) · [Packaged build Ribbon](benchmarks/v6-terminal-release-rest.json) · [Four screenshots](images/v6-spectrum-resting.png)

## Audio and exit

CAVA 1.0.0 on the authorized Terminal.app Core Audio tap took over after **M** started simulation, reacted to six seconds of quiet local system playback, and returned to **AUDIO SIMULATED** after playback stopped. A separate FIFO check fed synthetic PCM into installed CAVA and measured dominant band indexes 9 and 24 for 240 Hz and 2400 Hz, with zero in the silence checks. The visible load comparisons use fixture bands. The native tap tests verify real input and source switching. Two direct quiet Core Audio samples put CAVA at 0.38–0.50% of one core.

Launching by double-clicking a standalone executable can leave Terminal.app displaying a finished session because the launch shell runs `exit` afterward. Launching from an ordinary shell returns to its prompt. V5 could also hang independently when another process retained a wrapper’s audio pipe or when Crossterm’s Unix input reader encountered a closed controlling terminal. V6 uses Crossterm’s poll-based reader and restores the shell’s terminal and descriptor flags. The regression harness checks an interrupted audio startup, bounded pipe shutdown, child reaping, real shell input after exit, fullscreen backpressure and terminal closure.

The screenshots and asciicasts replay actual terminal output. They do not measure display scanout. [Rain with simulated rhythm](recordings/v6-rain-pointer.cast) · [Singularity camera sweep](recordings/v6-singularity-camera.cast)

## Build verification

The Apple Silicon executable is 1,624,416 bytes. The packaged tarball is 780,045 bytes. The archive checksum and executable bytes were verified. The 47 Rust tests, Clippy, format checks, PTY integration and compilation checks for Intel macOS, ARM Linux and Windows x64 passed. The PTY checks ran on macOS.
