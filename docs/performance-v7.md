# V7 performance

Measured on an M4 MacBook Air on 1 January 2027 with macOS per-process energy counters, in visible 150×40 windows with audio off. "Total" is NULL plus the terminal, above an idle window. Each case ran for about 2.5 seconds after a one-second warm-up.

## Terminal.app, original build and V7 back to back

| Scene | Before, draws/s | Before, mW | V7, draws/s | V7, mW |
| --- | ---: | ---: | ---: | ---: |
| Identity | 34.0 | 38 | 60.5 | 98 |
| Rain | 60.4 | 529 | 60.0 | 210 |
| Inferno | 60.4 | 447 | 60.0 | 79 |
| Dimension | 60.4 | 220 | 60.4 | 55 |
| Spectrum, silent | 1.3 | 1 | 60.4 | 61 |
| Orbit | 60.1 | 387 | 60.0 | 208 |
| Galaxy | 60.0 | 430 | 60.4 | 251 |
| Singularity | 60.0 | 149 | 60.4 | 118 |

Identity and silent Spectrum cost more because they now move at 60 draws a second. They used to slow down or stand still.

## The new pieces

| Piece | Terminal.app, draws/s | Terminal.app, mW | Ghostty, draws/s | Ghostty, mW |
| --- | ---: | ---: | ---: | ---: |
| Prism | 60.5 | 89 | 60.4 | 15 |
| Vinyl | 60.5 | 236 | 60.6 | 25 |
| Mask | 60.5 | 179 | 60.6 | 18 |
| Late Show | 60.0 | 39 | 60.1 | 9 |
| Curtain | 60.4 | 86 | 60.1 | 20 |
| Leviathan | 60.4 | 223 | 60.6 | 20 |
| Liberty | 60.5 | 139 | 60.6 | 28 |
| Codec | 60.0 | 54 | 60.4 | 16 |
| Trigger | 60.5 | 168 | 60.1 | 28 |
| Fog | 60.3 | 107 | 60.5 | 28 |

In Ghostty the eight older scenes now take 11–36 mW at 60 draws a second.

## What Terminal.app charges for

- **It repaints every row between the first change and the last.** One changed cell at the top and one at the bottom cost as much as redrawing the window. Moving parts are kept close together, and mild colour changes travel together in every other frame.
- **Inside those rows it charges for each change of style, moving or not.** A style is one text colour and one background colour. The bench in `src/lab.rs` uses `190 + 3.0 × style runs + 0.12 × glyphs` million instructions a second at 60 draws. Across the eighteen scenes above it is off by 6% on average and 18% at worst.
- **So two colours should be one style.** `weave` in `src/terminal.rs` finds the longest strips of a row that need only two colours and writes each in a single style, with spaces for one colour and blocks for the other. Measured back to back, it took 15–75% off every scene tried, without changing a pixel.
- **Glyphs the font lacks are the worst case.** Braille cost about ten times as much as a dot, so Terminal.app gets dots.

## Limits

- Energy readings move by tens of milliwatts between runs, and the same scene can cost more in one window than in another. Only numbers from the same run are compared above.
- With music playing, more of each picture moves. The offline bench estimates up to about 300 mW for Vinyl, Curtain, Rain and Galaxy. Those figures are not measured.
- Draws a second are completed writes to the terminal. They are not a measurement of what the display showed.
- Strips rely on `█` filling its whole cell. JetBrains Mono, used for these measurements, does. In SF Mono and Menlo the glyph stops about 15% short of the top, so Terminal.app may show thin horizontal lines in flat areas with those fonts. That comes from the font files and has not been seen on screen. Ghostty draws these blocks itself.

To repeat this, run `python3 scripts/energy.py --visible galaxy "worlds fog"` inside the terminal to measure. For estimates and pictures without a window, use `python3 scripts/stills.py out.png "fog | worlds fog | 150x40 | 4 | quiet"`, which needs NumPy and Pillow.
