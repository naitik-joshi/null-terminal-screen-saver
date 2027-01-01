# V7 performance

Measured on an M4 MacBook Air on 1 January 2027 with macOS per-process counters, in visible 150×40 windows with audio off. Each case ran for about 2.5 seconds after a one-second warm-up.

## Original build and V7 back to back

Work is what Terminal.app does above its idle level, in million instructions a second. Ghostty is the energy of NULL and the terminal together.

**Read the work columns as rough.** Another NULL was running full screen in the same Terminal.app, and it changes scene every 45 seconds. Its share was measured once per run and ranged from 2,060 to 3,230, so any figure here can be off by about 1,100.

| Scene | Before, draws/s | Before, work | V7, draws/s | V7, work | V7 in Ghostty, mW |
| --- | ---: | ---: | ---: | ---: | ---: |
| Identity | 34.0 | 690 | 60.4 | 2,150 | 17 |
| Rain | 60.0 | 4,050 | 60.4 | 2,010 | 36 |
| Inferno | 60.3 | 3,510 | 60.0 | 3,760 | 34 |
| Dimension | 60.5 | 2,330 | 60.5 | 1,250 | 15 |
| Spectrum, silent | 0.8 | 0 | 60.4 | 3,600 | 34 |
| Orbit | 60.4 | 3,520 | 60.5 | 2,780 | 21 |
| Galaxy | 60.3 | 3,380 | 60.6 | 1,960 | 20 |
| Singularity | 60.5 | 1,680 | 59.9 | 2,220 | 19 |

Rain and Galaxy clearly ask for less than they did, and Dimension very likely does. Orbit, Inferno and Singularity are too close to call. Identity and silent Spectrum used to slow down or stand still. They now move at 60 draws a second, and that is not free.

Ghostty spends 15–39 mW on everything measured there, which also covered Curtain at 16 and Leviathan at 39 mW. For a screensaver that runs for hours, it is the better host by far.

## The new pieces in Terminal.app

| Piece | Draws/s | Work |
| --- | ---: | ---: |
| Prism | 60.1 | 990 |
| Vinyl | 60.3 | 2,210 |
| Mask | 60.6 | 2,210 |
| Late Show | 60.0 | 1,500 |
| Curtain | 60.6 | 2,190 |
| Leviathan | 60.0 | 2,900 |
| Liberty | 60.3 | 1,690 |
| Codec | 60.5 | 360 |
| Trigger | 60.4 | 2,040 |
| Fog | 60.5 | 1,740 |

## What Terminal.app charges for

- **It repaints every row between the first change and the last.** One changed cell at the top and one at the bottom cost as much as redrawing the window. Moving parts are kept close together, and mild colour changes travel together in every other frame.
- **Inside those rows it charges for each change of style, moving or not.** A style is one text colour and one background colour. The bench in `src/lab.rs` uses `190 + 3.0 × style runs + 0.12 × glyphs` million instructions a second at 60 draws. That was fitted to an earlier set of scenes.
- **A flat cell can join its neighbour.** A space shows no text colour, so it takes the one beside it and both become one run.
- **Glyphs the font lacks are the worst case.** Braille cost about ten times as much as a dot, so Terminal.app gets dots.

## The saving that had to go

An earlier V7 build wrote strips of two colours in a single style, with `█` for one of them. It saved 15–75%, and it relied on `█` filling its cell. Terminal.app rounds each row up to whole pixels, so on a real screen the glyph ends a pixel short and every strip let a hairline through. This is true of any font.

- Flat areas are always background colour now.
- Part blocks are turned so that the missing pixel shows the colour already along the top of the cell, or the darker of the two.
- Long upright edges in drawings stop at whole cells, because a half block cannot hide that pixel.

The numbers above include all of this. Figures published for the earlier build were lower and no longer apply.

## Limits

- A clean Terminal.app run, with nothing else open in it, is still to be done. Until then no milliwatts are given for it. `scripts/energy.py` now measures the idle level on both sides of every case and reports how far it moved as `idle_drift`.
- The window has to stay uncovered. Terminal.app draws next to nothing for a hidden one, and the reading comes out near zero.
- With music playing, more of each picture moves. The bench puts Ribbon about 15% higher and the other side of Fog about 50% higher than at rest. Those figures are not measured.
- Draws a second are completed writes to the terminal. They are not a measurement of what the display showed.

To repeat this, run `python3 scripts/energy.py --visible galaxy "worlds fog"` inside the terminal to measure. For estimates and pictures without a window, use `python3 scripts/stills.py out.png "fog | worlds fog | 150x40 | 4 | quiet"`, which needs NumPy and Pillow.
