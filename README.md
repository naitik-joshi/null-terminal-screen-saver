# NULL

An audio-reactive terminal screensaver with eight scenes, six flagship palettes, and optional clocks. It starts in Identity with the Acid palette. The default scene cycle advances every 30 seconds.

![Identity after its visual redesign](docs/images/identity.png)

[Identity before](docs/images/identity-before.png) · [All eight scenes](docs/images/scenes.png) · [Flagship palettes](docs/images/flagship-palettes.png) · [Clock faces](docs/images/clock-styles.png)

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

## Scenes and recordings

| Scene | Composition | Terminal recording |
| --- | --- | --- |
| **Identity** | A large title assembles from particles, settles into a layered face, and briefly separates into colored layers before it reconstructs. | [Before](docs/recordings/identity-before.cast) · [After](docs/recordings/identity.cast) |
| **Rain** | Three depths of falling glyphs, traveling musical fronts, and a ripple that deflects nearby streams as the pointer moves. | [Rain](docs/recordings/rain.cast) |
| **Inferno** | Interpolated heat, two-tone flames, sparks, and local turbulence under the pointer. | [Inferno](docs/recordings/inferno.cast) |
| **Dimension** | Sub-cell shading on the torus and sphere, plus the existing wireframe cube. | [Dimension](docs/recordings/dimension.cast) |
| **Spectrum** | Mirror, Bars, Radial, Ribbon, and Waterfall. Frequency, amplitude, single-color, and rainbow color modes remain available. | [Spectrum](docs/recordings/spectrum.cast) |
| **Orbit** | A shaded sun, six orbiting planets, rings, and moons. | [Orbit](docs/recordings/orbit.cast) |
| **Galaxy** | A rotating three-arm spiral with layered dust and a bright nucleus. | [Galaxy](docs/recordings/galaxy.cast) |
| **Singularity** | A dark silhouette surrounded by bent light, a luminous disk, and orbiting particles. | [Singularity](docs/recordings/singularity.cast) |

`null hyperspace` still opens Singularity. Old `scene = "hyperspace"` settings load as Singularity. The captures replay real terminal output. Rain and Spectrum use synthetic frequency bands in the recordings. Play a recording with `asciinema play docs/recordings/identity.cast`. [All five Spectrum styles](docs/images/spectrum-styles.png)

## Controls

| Key | Action |
| --- | --- |
| **Left / Right** | Change scene |
| **Up / Down** | Change intensity |
| **C / R** | Cycle palettes or pick a random scene |
| **V / Shift+V** | Next or previous Spectrum style or Dimension object |
| **A / T** | Toggle audio or identity |
| **H / F** | Toggle HUD or cycle 60, 30, 15, and Adaptive |
| **S / ?** | Open settings or help |
| **Space** | Pause or resume |
| **Esc** | Close help or cancel settings |
| **Q / Ctrl+C** | Quit |

The settings panel uses arrows to navigate and change values, **Enter** to edit text, **Tab** to preview and **Ctrl+S** to save. **Ctrl+R**, then **Y**, previews factory defaults. **Esc** cancels the edit. Main scene and internal variant timers are independent. Each scene remembers its internal position during a session. Showcase waits for a full internal sequence before advancing. Explicit `--style` and `--object` selections hold their variants while those scenes are active.

The six flagship palettes are **Acid, Mocha Dark, Matrix, Ember, Glacier, and Mono**. Switch on **Extended palettes** in Settings to include all previous palettes in the carousel. Existing selections and command-line identifiers continue to work. Mocha Dark uses Catppuccin Mocha accents on NULL's custom dark background. [Official palette](https://catppuccin.com/palette/) · [License notice](docs/licenses/catppuccin.txt)

## Audio and information

On macOS, grant your terminal **System Audio Recording Only**, then use **Ctrl+A** in NULL's settings to try CAVA's Core Audio tap. Use **Ctrl+S** to keep the setup or `null spectrum --audio-setup` for one session. Linux and Windows use the existing playback backends. [Audio setup and validation](docs/audio.md)

Clock, date, battery, weather, HUD, and draw-rate information are independently optional. Choose Compact, Large, Flip, Analog, Retro Digital, or Outline with scene-aware or manual placement, 12- or 24-hour time, and optional seconds. Weather starts after explicitly saving a location and the weather preference. Results are cached and refreshed about every 45 minutes. [Open-Meteo terms](https://open-meteo.com/en/terms)

## Configuration and testing

Use `null doctor` to find the settings file. `NULL_CONFIG` selects a separate file. Command-line choices apply to the current session. Updates preserve existing explicit settings.

```toml
scene = "identity"
theme = "acid"
extended_palettes = false
fps = "smooth"
cycle = true
cycle_seconds = 30
variant_cycle = true
variant_seconds = 10
showcase = false
audio = true
mouse = true
clock = false
clock_style = "compact"
weather = false
show_fps = false
```

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/terminal_check.py
```

Terminal.app measurements distinguish scene generation, completed terminal draws, and physical presentation. The optional draw-rate HUD measures completed writes. [Performance and known limits](docs/performance.md)

Identity draws on the portfolio's timed reveal and uses Space Grotesk glyph masks. [Portfolio](https://naitikjoshi.com.np/) · [Font notice](docs/licenses/space-grotesk.txt) · [MIT license](LICENSE)
