# NULL

An audio-reactive terminal screensaver with ten scenes, six flagship palettes, and optional clocks. It moves at 60 frames a second. In Ghostty that takes about 15–40 mW on an M4 MacBook Air. Fresh profiles open in **Spectrum / Ribbon** with Mocha Dark. Scenes cycle every 45 seconds, with 20 seconds per internal variant. Showcase lets each Spectrum style, Dimension object, record and world finish its turn.

![Identity, Rain, Inferno, Dimension, Spectrum, Orbit, Galaxy and Singularity](docs/images/v7-scenes.png)

[Flagship palettes](docs/images/flagship-palettes.png) · [Clock faces](docs/images/clock-styles.png)

## Run

Build from a checkout with stable Rust or unpack the local release archive.

```sh
cargo build --release --locked
./target/release/null
./target/release/null identity --theme mocha-dark --text "YOUR NAME"
./target/release/null orbit
./target/release/null singularity --theme ember
./target/release/null dimension --object cube
./target/release/null spectrum --style ribbon --spectrum-color frequency
./target/release/null rain --clock-style analog --eco
./target/release/null records vinyl
./target/release/null worlds leviathan
./target/release/null doctor
```

Use `cargo install --path . --locked` to put `null` on PATH. On Windows, use `target\release\null.exe` in a VT-compatible console.

On macOS, launch from an open shell to return to the same shell with **Q** or **Ctrl+C**. When Finder opens an executable in Terminal.app, the window title can end in `; exit`. The startup shell exits after NULL and Terminal may keep that finished window open according to its profile. A new tab gives you a fresh prompt, or you can change **Terminal → Settings → Profiles → Shell → When the shell exits** yourself.

## Scenes

Every scene answers the pointer, a click and the music in its own way.

| Scene | Composition | Pointer and click |
| --- | --- | --- |
| **Identity** | Your title as a signal that will not quite hold. Slices slip, colours come apart and letters turn to noise, over still water. | Corrupts whatever it passes over. A click shatters the letters, and they find their way back. |
| **Rain** | Falling glyphs that land in a pool and leave rings. | Streams part around the pointer. A click opens a gap and sends out a wave. |
| **Inferno** | Tongues of flame, from ember red to white heat. | Leaves a trail of fire and sparks wherever it goes. A click sets the air alight. |
| **Dimension** | A torus, sphere or cube, shaded pixel by pixel. | Sweep across it to spin it. A click gives it a shove. |
| **Spectrum** | Mirror, Ribbon, Halo and Terrain over 64 bands, each with a resting form for silence. | Lifts the sound under the pointer. A click sends a ring outward. |
| **Orbit** | Planets with moons, rings and an asteroid belt around one sun. | Shifts the view. A click drops in a comet, which whips round the sun. |
| **Galaxy** | A spiral with dust lanes and bright arms. | Sweep across the disc to drag it round. A click sets off a nova. |
| **Singularity** | A black hole that bends the light of its own disc. | Moves the camera around it. A click feeds it. |

![Mirror, Ribbon, Halo and Terrain with music playing](docs/images/v7-spectrum.png)

### Records

Five pieces for records worth keeping. `null records` plays them in turn, and `null records vinyl` stays on one.

![Prism, Vinyl, Mask, Late Show and Curtain](docs/images/v7-records.png)

| Piece | For | Pointer and click |
| --- | --- | --- |
| **Prism** | Pink Floyd | Tilts the beam. A click sends a pulse down it, the six colours follow the spectrum, and a heartbeat shows up in the green. |
| **Vinyl** | all of it | Scratch the disc, or click to drop the needle somewhere else. The grooves are the last seconds of sound, and the dots on the rim stand still at the right speed. |
| **Mask** | MF DOOM | Carries the lamp across the metal, and the eyes behind it follow. A click strikes it. |
| **Late Show** | TV Girl | Disturbs the picture, like a hand near the aerial. A click changes the channel. The cat does not care. |
| **Curtain** | Eminem | Aims the light at whoever is under the hood. A click swings the microphone, and the crowd wakes up when something plays. |

### Worlds

Five places from games worth replaying. `null worlds` visits them in turn, and `null worlds fog` stays in one.

![Leviathan, Liberty, Codec, Trigger and Fog](docs/images/v7-worlds.png)

| Place | For | Pointer and click |
| --- | --- | --- |
| **Leviathan** | God of War | Turns the wind and draws the serpent's eye. A click throws the axe there, and it comes back. |
| **Liberty** | Grand Theft Auto IV | Leads the helicopter over the trains, the traffic and the ferry. Every click earns a star. |
| **Codec** | Metal Gear Solid | Turns the dial off the channel. A click raises the alarm. |
| **Trigger** | Devil May Cry | Cuts the air and earns a style rank. A click pulls the trigger. |
| **Fog** | Silent Hill 2 | Points the torch. A click shows the other side of the place, and what walks there. |

These are original drawings made for NULL. They use no logos, cover art, lyrics or likenesses of real people, and are not affiliated with any artist or studio. Both scenes bring their own colours, so the palette setting does not change them. In small windows the clock shrinks to one line to keep clear of the picture.

The pictures above are rendered from the program's own frames by `scripts/stills.py`. The [recordings](docs/recordings) are real terminal output from earlier versions, before the scenes were redrawn. `null hyperspace` and old `scene = "hyperspace"` settings select Singularity. For Spectrum, legacy `bars`, `radial`, and `waterfall` select Mirror, Halo, and Terrain.

## Controls

| Key | Action |
| --- | --- |
| **Left / Right** | Change scene |
| **Up / Down** | Change intensity |
| **C / R** | Cycle palettes or pick a random scene |
| **V / Shift+V** | Next or previous Spectrum style, Dimension object, record or world |
| **A / T** | Toggle system audio or identity |
| **M** | Toggle simulated music fallback for this session |
| **H / F** | Toggle HUD or cycle 60, 30, 15, and Adaptive |
| **S / ?** | Open settings or help |
| **Space** | Pause or resume |
| **Esc** | Close help or cancel settings |
| **Q / Ctrl+C** | Quit |

The settings panel uses arrows to navigate and change values, **Enter** to edit text, **Tab** to preview and **Ctrl+S** to save. **Ctrl+R**, then **Y**, previews factory defaults. **Esc** cancels the edit. Main scene and internal variant timers are independent. Each scene remembers its internal position during a session. Showcase waits for a full internal sequence before advancing. Explicit `--style`, `--object`, record and world selections hold while those scenes are active.

The six flagship palettes are **Acid, Mocha Dark, Matrix, Ember, Glacier, and Mono**. Switch on **Extended palettes** in Settings to include all previous palettes in the carousel. Existing selections and command-line identifiers continue to work. Mocha Dark uses Catppuccin Mocha accents on NULL's custom dark background. [Official palette](https://catppuccin.com/palette/) · [License notice](docs/licenses/catppuccin.txt)

## Audio and information

**M** supplies a rhythmic visual signal during silence. The HUD shows **AUDIO SIMULATED** while it is in use. Real audio automatically takes over and the fallback resumes after playback. Simulation works offline with system capture off and produces no sound.

On macOS, grant your terminal **System Audio Recording Only**, then use **Ctrl+A** in NULL's settings to try CAVA's Core Audio tap. Use **Ctrl+S** to keep the setup or `null spectrum --audio-setup` for one session. Linux and Windows use the existing playback backends. [Audio setup and validation](docs/audio.md)

Clock, date, battery, weather, HUD, and draw-rate information are independently optional. Choose Compact, Large, Flip, Analog, Retro Digital, or Outline with scene-aware or manual placement, 12- or 24-hour time, and optional seconds. Weather starts after explicitly saving a location and the weather preference. Results are cached and refreshed about every 45 minutes. [Open-Meteo terms](https://open-meteo.com/en/terms)

## Configuration and testing

Use `null doctor` to find the settings file. `NULL_CONFIG` selects a separate file. Command-line choices apply to the current session. Updates preserve existing explicit settings.

```toml
scene = "spectrum"
theme = "mocha-dark"
fps = "smooth"
intensity = 80
spectrum = "ribbon"
spectrum_color = "frequency"
spectrum_palette = "global"
dimension = "auto"
record = "prism"
world = "leviathan"
cycle = true
cycle_seconds = 45
variant_cycle = true
variant_seconds = 20
showcase = true
shuffle = false
extended_palettes = false
audio = true
audio_setup = false
sensitivity = 100
mouse = true
exit_on_input = false
ascii = false
clock = true
clock_style = "large"
clock_format = "hour12"
clock_seconds = true
date_style = "weekday"
information_layout = "auto"
weather = false
weather_location = ""
weather_unit = "celsius"
battery = false
hud = false
show_fps = true

[identity]
text = "NULL"
subtitle = ""
secondary = ""
layout = "auto"
visible = true
date = true
```

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/terminal_check.py
```

Terminal.app measurements distinguish scene generation, completed terminal draws, and physical presentation. The optional draw-rate HUD measures completed writes. [V7 measurements](docs/performance-v7.md) · [V6 performance and known limits](docs/performance-v6.md) · [V5 baseline report](docs/performance-v5.md)

Identity draws on the portfolio's timed reveal and uses Space Grotesk glyph masks. [Portfolio](https://naitikjoshi.com.np/) · [Font notice](docs/licenses/space-grotesk.txt) · [MIT license](LICENSE)
