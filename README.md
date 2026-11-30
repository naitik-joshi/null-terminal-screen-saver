# NULL

Six terminal scenes, from ASCII typography and digital rain to glowing fire and a warped starfield. Run `null` to start with Identity in Acid. A fresh install cycles through the scenes every 30 seconds.

![NULL Identity in Acid, captured from the release's terminal output](docs/images/identity.png)

[Before](docs/images/scenes-before.png) · [After](docs/images/scenes.png) · [Large-grid Identity](docs/images/identity-large.png) · [Large-grid Inferno](docs/images/inferno-large.png) · [Catppuccin flavors](docs/images/catppuccin.png)

## Install

Build from a local checkout with stable Rust.

```sh
cargo install --path . --locked
null
```

To try the build without installing, run `cargo build --release --locked` and use `./target/release/null`. On Windows, use `target\release\null.exe` in a VT-compatible console. The local release archive includes the native binary and a short setup guide. Its SHA-256 checksum is alongside it.

```sh
null identity --text "YOUR NAME" --theme mocha
null dimension --object cube
null spectrum --style ribbon --spectrum-color frequency --spectrum-palette cool
null rain --eco --no-audio
null --settings
null doctor
```

## Scenes

| Scene | Motion | Terminal recording |
| --- | --- | --- |
| **Identity** | Large ASCII letterforms sit above layered rain, moving scan light and short chromatic glitches. | [Identity](docs/recordings/identity.cast) |
| **Rain** | Three depths of rain use separate character sets, bright stream heads and traveling audio pulses. | [Rain](docs/recordings/rain.cast) |
| **Spectrum** | Bars, Mirror, Radial, Ribbon and Waterfall use frequency bands. Silence leaves a quiet scanning line. | [Spectrum](docs/recordings/spectrum.cast) |
| **Dimension** | A torus, sphere and wireframe cube rotate under directional light. | [Dimension](docs/recordings/dimension.cast) |
| **Inferno** | Two-tone half blocks render rising heat, wind, flame tongues and sparks. | [Inferno](docs/recordings/inferno.cast) |
| **Hyperspace** | Tilted nebula arms surround a warped lens as stars curve past the viewer. | [Hyperspace](docs/recordings/hyperspace.cast) |

The images and asciicasts come from real terminal streams. Play a recording with `asciinema play docs/recordings/identity.cast`. The Spectrum recording and comparison sheet use synthetic frequency bands to show the audio-driven modes. Ribbon displays frequency amplitudes. Waterfall displays recent frequency history. [Spectrum styles](docs/images/spectrum-styles.png) · [Hyperspace in Mocha](docs/images/hyperspace-mocha.png)

Spectrum can follow the global theme or assign colors by frequency, amplitude, a single gradient, or a rainbow. Its separate accent presets include Catppuccin, cool, warm and monochrome. The global theme controls the terminal background and overlays.

## Controls

| Key | Action |
| --- | --- |
| **Left / Right** | Change scene |
| **Up / Down** | Change intensity |
| **C / R** | Change palette or pick a random scene |
| **V** | Cycle Spectrum styles or Dimension objects |
| **A / T** | Toggle audio or identity |
| **H / F** | Toggle HUD or cycle 60, 30, 15 and Adaptive |
| **S / ?** | Open settings or help |
| **Space** | Pause or resume |
| **Esc** | Close help or cancel settings |
| **Q / Ctrl+C** | Quit |

Settings keep the same scrolling terminal panel. Use arrows to navigate and change values, **Enter** to edit text, **Tab** to preview and **Ctrl+S** to save. Use **Ctrl+R**, then **Y**, to load factory defaults into the preview. **Esc** cancels the edit. Mouse interaction is on by default and can be disabled.

## Audio and optional information

Run `null doctor` to check CAVA and the capture method. On macOS 14.2 or later, grant the terminal **System Audio Recording Only**, then press **Ctrl+A** in NULL’s settings to try the Core Audio tap. Save the setup with **Ctrl+S**. For a one-session test, use `null spectrum --audio-setup`. On Linux, NULL uses a PipeWire or PulseAudio playback monitor. On Windows, it uses WASAPI playback loopback through CAVA. [Audio setup and verification](docs/audio.md)

Clock, date, battery, weather, HUD and completed-draw rate have independent switches. Clock options include a large or compact face, 12- or 24-hour time and optional seconds. Identity and information have separate placement settings. The battery line is available on supported macOS, Linux and Windows devices.

Weather starts after you save **Show weather** with a city or coordinates. NULL sends only the manual location to Open-Meteo, uses the installed `curl` command with strict time limits, and refreshes about every 45 minutes. It reuses cached readings and marks stale results. The public endpoint is for non-commercial use. [Open-Meteo weather data](https://open-meteo.com/) · [Open-Meteo terms](https://open-meteo.com/en/terms)

## Configuration

Settings are stored as TOML. Use `null doctor` for the current path, or set `NULL_CONFIG` for a separate profile. Command-line overrides apply only to the session. Updates keep existing explicit values, and saving over malformed TOML first preserves a backup.

```toml
scene = "identity"
theme = "acid"
fps = "smooth"            # smooth, balanced, eco, adaptive
intensity = 55
cycle = true
cycle_seconds = 30
mouse = true
audio = true
audio_setup = false      # configure once with Ctrl+A in settings on macOS
spectrum = "mirror"
spectrum_color = "global"
clock = false
weather = false
battery = false
hud = false
show_fps = false

[identity]
text = "NULL"
subtitle = ""
secondary = ""
layout = "auto"
visible = true
date = false
```

## Performance and development

All scenes honor 60 FPS, 30 FPS, 15 FPS and Adaptive. The renderer sends complete changed-frame transactions and skips unchanged states. The optional draw-rate HUD measures completed terminal draws. Display presentation is controlled by the emulator. Use `--ascii` for basic color and glyphs or `NO_COLOR` for uncolored output. [Four-grid measurements and known limitations](docs/performance.md)

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/terminal_check.py
```

The terminal checks and packaging scripts use Python 3.11 or later. GitHub Actions define native jobs for Apple Silicon and Intel macOS, GNU/Linux on x86-64 and ARM64, and Windows x86-64.

Identity takes visual cues from the portfolio boot sequence and uses Space Grotesk glyph masks under the SIL Open Font License. The original eight themes remain available alongside Catppuccin Mocha, Macchiato, Frappé and Latte. [Portfolio](https://naitikjoshi.com.np/) · [Space Grotesk notice](docs/licenses/space-grotesk.txt) · [Official Catppuccin palette](https://catppuccin.com/palette/) · [Catppuccin notice](docs/licenses/catppuccin.txt) · [MIT license](LICENSE)
