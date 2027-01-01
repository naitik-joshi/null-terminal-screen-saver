# V7 plan

Two goals that have to hold at the same time: every screen worth looking at, and a laptop that does not notice NULL is running.

## What the audit found

Measured on an M4 MacBook Air, Terminal.app at 150×40, with macOS per-process energy counters.

| Finding | Evidence | Consequence |
| --- | --- | --- |
| The terminal spends the energy, not NULL. | Inferno: 7 mW in NULL, 467 mW in Terminal.app. | Faster maths is worth almost nothing. Fewer and smaller redraws are worth everything. |
| Terminal cost follows the redrawn area. | At the same 60 draws/s, Terminal.app ranges from 111 to 467 mW by scene. Dropping to 30 only saves 14–39%. | Keep 60 fps and shrink what changes in each frame. |
| NULL wakes the CPU 130–800 times a second. | `pkg_idle_wkups` + `interrupt_wkups`. | Polling threads and paced partial writes need to block instead. |
| Shading is coarse. | 12 steps per colour, one glyph shape per half cell. | Visible bands and stair-stepped edges. |
| The interface sits on the art. | The large clock covers Galaxy, Dimension and Singularity. A draw counter is on by default. | Overlays need to be smaller, placed per scene, and quiet. |
| Silence is nearly empty. | Mirror, Ribbon and Terrain at rest are thin outlines. | The default screen needs a real composition with no music. |

## Frame rate comes first

Everything that visibly moves is drawn at 60 frames a second, by default, on battery or mains, focused or not. That is a requirement and not a trade. Halving the rate only saved Terminal.app 14–39% anyway, because its cost follows *what* is redrawn far more than *how often*. So the savings have to come from the contents of each frame.

## Energy rules

1. **Sixty, always.** A release is rejected if a moving scene completes fewer than 58 draws/s at 150×40 in Terminal.app, with or without music.
2. **Bake, then light.** Anything that does not move is drawn once per window size and copied. Only light, water, snow and smoke are computed per frame.
3. **Do not send what nobody can see.** A cell is only redrawn when its colour has moved by more than the eye can pick out from what is already on screen.
4. **Block, never poll.** Threads sleep until there is data or a deadline. A full pipe is waited on, not retried.
5. **A still picture costs nothing.** When nothing on screen moves, nothing is computed or sent.
6. **Lower rates are the user's choice.** 30, 15 and a battery saver stay available in Settings, all off by default.

## Design rules

- One idea per screen. Nothing on screen that the idea does not need.
- Every scene answers the pointer, a click and the music, each in its own way.
- Tributes use original drawings, colour and behaviour. No logos, lyrics, cover art or real faces.
- A short caption names the piece on arrival and then leaves.

## Scenes

**Existing scenes** keep their names and ideas: Identity, Rain, Inferno, Dimension, Spectrum, Orbit, Galaxy, Singularity.

**Records**, for the music:

| Piece | For | Picture | Pointer / click |
| --- | --- | --- | --- |
| Prism | Pink Floyd | White light enters a glass prism and leaves as six bands driven by the spectrum. A heartbeat runs down the light. | Tilt the beam / send a pulse |
| Mask | MF DOOM | A riveted steel mask, lit by a moving lamp, with one orange square. | Carry the lamp / strike the metal |
| Late Show | TV Girl | A television in a dark room, a smoker in halftone pink and blue. | Tune the picture / change channel |
| Curtain | Eminem | Red curtains, one hanging microphone, one light, a crowd with its hands up. | Aim the light / swing the mic |
| Vinyl | all of it | A record whose grooves are the last seconds of sound. | Scratch / drop the needle |

**Worlds**, for the games:

| Piece | For | Picture | Pointer / click |
| --- | --- | --- | --- |
| Leviathan | God of War | A frost axe standing in snow under an aurora. | Wind / throw and recall the axe |
| Liberty | GTA IV | A city across black water at night, amber light and rain. | Helicopter searchlight / wanted level |
| Codec | Metal Gear Solid | A green radio screen between two voices. | Tune the frequency / alert |
| Trigger | Devil May Cry | A red moon, cathedral spires and a style rank that has to be earned. | Cut / devil trigger |
| Fog | Silent Hill 2 | A lakeside road with something standing in it. | Flashlight / radio |

## What building it taught

The second row of the audit table was only half right. Terminal.app repaints every row between the first change and the last, and what it charges for in those rows is changes of style, not area. Flat pictures in few colours are therefore the cheap ones, which suits them. [Measurements](performance-v7.md)

A trick that wrote two colours as one style saved the most, and had to go. It relied on `█` filling its cell, and on a real screen it does not: Terminal.app rounds rows up to whole pixels, so every strip let a hairline through. Flat areas are now always background colour, blocks are turned so that any gap shows the colour already along the top of the cell, and long upright edges stop at whole cells. `scripts/stills.py` draws that missing pixel, so it cannot hide again.

The first round also took something away. Identity lost its glitch and Inferno stopped following the pointer, because both were judged as still pictures. Scenes are now looked at with the pointer moving and with music, at three or more window sizes.

## Order of work

Engine first, so every new picture is drawn on the cheap path from the start. Then the existing scenes, Records, Worlds and the interface. Each round ends with rendered stills, an energy run and the full test suite.
