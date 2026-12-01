# NULL

An audio-reactive terminal screensaver with eight scenes, six flagship palettes, and optional clocks. Fresh profiles open in **Spectrum / Ribbon** with Mocha Dark. Scenes cycle every 45 seconds, with 20 seconds per internal variant. Showcase lets each Spectrum style and Dimension object finish its turn.

![Eight live terminal compositions](docs/images/scenes.png)

[Identity before the seam fix](docs/images/v5-identity-before.png) · [After the fix](docs/images/v5-identity-after.png) · [Flagship palettes](docs/images/flagship-palettes.png) · [Clock faces](docs/images/clock-styles.png)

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
./target/release/null doctor
```

Use `cargo install --path . --locked` to put `null` on PATH. On Windows, use `target\release\null.exe` in a VT-compatible console.

On macOS, launch from an open shell to return to the same shell with **Q** or **Ctrl+C**. When Finder opens an executable in Terminal.app, the window title can end in `; exit`. The startup shell exits after NULL and Terminal may keep that finished window open according to its profile. A new tab gives you a fresh prompt, or you can change **Terminal → Settings → Profiles → Shell → When the shell exits** yourself.

## Scenes and recordings

| Scene | Composition | Terminal recording |
| --- | --- | --- |
| **Identity** | A large title assembles from particles, settles into a layered face, and briefly separates into colored layers before it reconstructs. | [Before](docs/recordings/identity-before.cast) · [After](docs/recordings/identity.cast) |
| **Rain** | Three depths of falling glyphs, traveling musical fronts, and glyph streams that carry momentum around the pointer and leave curved wakes. | [Rain interaction](docs/recordings/v6-rain-pointer.cast) |
| **Inferno** | Interpolated heat, two-tone flames, sparks, and local turbulence under the pointer. | [Inferno](docs/recordings/inferno.cast) |
| **Dimension** | Sub-cell shading on the torus and sphere, plus the existing wireframe cube. | [Dimension](docs/recordings/dimension.cast) |
| **Spectrum** | Mirror, Ribbon, Halo, and Terrain. Each style settles into its own still composition in silence. In Terrain the bright front ridge follows the current spectrum from bass (left) to treble (right). The dimmer slopes behind it preserve recent sound. | [Halo](docs/recordings/halo.cast) · [Terrain](docs/recordings/terrain.cast) |
| **Orbit** | Six sunlit planets, cloud bands, moons and a belt of asteroids move through a layered star field. | [Orbit](docs/recordings/orbit.cast) |
| **Galaxy** | A rotating spiral with dark dust lanes and star clusters embedded in its luminous arms. | [Galaxy](docs/recordings/galaxy.cast) |
| **Singularity** | A lensed black hole with shearing gas, orbiting dust and an eased camera. Move the pointer upward to reveal the disk and sideways to change the view. | [Camera sweep](docs/recordings/v6-singularity-camera.cast) |

`null hyperspace` and old `scene = "hyperspace"` settings select Singularity. For Spectrum, legacy `bars`, `radial`, and `waterfall` select Mirror, Halo, and Terrain. The images and recordings replay actual terminal output. Play a recording with `asciinema play docs/recordings/v6-singularity-camera.cast`. [Quiet Spectrum styles](docs/images/v6-spectrum-resting.png) · [Singularity edge-on](docs/images/v6-singularity-edge.png) · [Inclined view](docs/images/v6-singularity-inclined.png) · [Rain wake](docs/images/v6-rain-pointer.png)

## Controls

| Key | Action |
| --- | --- |
| **Left / Right** | Change scene |
| **Up / Down** | Change intensity |
| **C / R** | Cycle palettes or pick a random scene |
| **V / Shift+V** | Next or previous Spectrum style or Dimension object |
| **A / T** | Toggle system audio or identity |
| **M** | Toggle simulated music fallback for this session |
| **H / F** | Toggle HUD or cycle 60, 30, 15, and Adaptive |
| **S / ?** | Open settings or help |
| **Space** | Pause or resume |
| **Esc** | Close help or cancel settings |
| **Q / Ctrl+C** | Quit |

The settings panel uses arrows to navigate and change values, **Enter** to edit text, **Tab** to preview and **Ctrl+S** to save. **Ctrl+R**, then **Y**, previews factory defaults. **Esc** cancels the edit. Main scene and internal variant timers are independent. Each scene remembers its internal position during a session. Showcase waits for a full internal sequence before advancing. Explicit `--style` and `--object` selections hold their variants while those scenes are active.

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

Terminal.app measurements distinguish scene generation, completed terminal draws, and physical presentation. The optional draw-rate HUD measures completed writes. [V6 performance and known limits](docs/performance-v6.md) · [V5 baseline report](docs/performance-v5.md)

Identity draws on the portfolio's timed reveal and uses Space Grotesk glyph masks. [Portfolio](https://naitikjoshi.com.np/) · [Font notice](docs/licenses/space-grotesk.txt) · [MIT license](LICENSE)
