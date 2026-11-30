# NULL

Six procedural scenes for your terminal, with your own identity text and optional system audio. Launch `null` for Identity in Acid, with a 60 FPS presentation ceiling. Everything runs locally.

![NULL Identity in the Acid palette](docs/images/identity.png)

_Identity replayed from the release binary's terminal output._

[Large-grid Identity](docs/images/identity-large.png) · [Terminal recording](docs/recordings/identity.cast). Play the recording with `asciinema play docs/recordings/identity.cast`.

## Install and run

Build from a local checkout with stable Rust.

```sh
cargo install --path . --locked
null
```

You can also build without installing and run `./target/release/null` after `cargo build --release --locked`. On Windows, use `target\release\null.exe` in Windows Terminal or another VT-compatible console. Release archives include a native binary and a SHA-256 checksum.

```sh
null rain
null identity --text "YOUR NAME"
null spectrum --theme purple
null --shuffle --eco
null --fps 30 --no-audio
null --settings
null doctor
```

## Scenes

![Terminal captures of all six scenes](docs/images/scenes.png)

[Prototype captures at the same 96×30 grid](docs/images/scenes-before.png) · [Large-grid Inferno](docs/images/inferno-large.png)

| Scene | What moves |
| --- | --- |
| **Identity** | Wide letterforms made of terminal characters, restrained RGB glitches, layered rain, and a travelling signal line. |
| **Rain** | Three depths of rain with shifting curtains, luminous leaders, and fading trails. |
| **Spectrum** | Mirrored, upright, or radial frequency bands with fractional heights and decaying peaks. A labeled signal sweep marks standby. |
| **Dimension** | A larger torus, sphere, and wireframe cube rotate under directional light with depth sorting. |
| **Inferno** | Flame tongues, amber cores, and embers rise through a cooling heat field. Acid uses a warm fire palette here. Ice gives blue fire. |
| **Hyperspace** | An inclined dust band frames the vanishing point. Near stars leave longer trails as the scene eases into warp. |

Each scene places identity text within its own composition. Identity uses large type where it fits. Titles in narrow terminals fall back to a compact line. The eight palettes are Acid, Matrix, Mono, Amber, Cyberpunk, Purple, Ice, and RGB.

## Controls

| Key | Action |
| --- | --- |
| **Left / Right** | Previous or next scene |
| **Up / Down** | Change intensity |
| **C / R** | Cycle palette or pick a random scene |
| **A / T** | Toggle audio or identity |
| **H / F** | Toggle HUD and clock or cycle 60, 30, 15, and Adaptive FPS |
| **S / ?** | Open settings or help |
| **Space** | Pause or resume |
| **Esc** | Close help or cancel settings |
| **Q / Ctrl+C** | Quit |

In settings, use the arrows to navigate or change a value, **Enter** to edit text, **Tab** to preview, and **Ctrl+S** to save. Use **Restore defaults** to preview the default configuration before saving. Mouse response and exit-on-input are configurable.

## System audio

CAVA is optional. With CAVA 1.0+ on a compatible macOS, NULL uses a Core Audio tap. On Linux it uses a PipeWire or PulseAudio playback monitor. On Windows it uses CAVA's WASAPI playback loopback. Each scene falls back to ambient animation when the system is quiet or capture is unavailable. Press **H** to see the audio status.

Run `null doctor` for paths and capture diagnostics. See permission and loopback setup for each platform. [System audio guide](docs/audio.md)

## Configuration

Settings are saved as TOML. Run `null doctor` to find the platform's configuration path, or set `NULL_CONFIG` to use a separate file. Missing settings take their defaults. If you save over malformed TOML, NULL first preserves the original bytes in a `config.invalid-*.toml` backup. Command-line values apply to the current session.

```toml
scene = "identity"
theme = "acid"
fps = "smooth"        # smooth, balanced, eco, adaptive
audio = true
intensity = 55
cycle = false
cycle_seconds = 45
hud = false
mouse = false
spectrum = "mirror"   # mirror, bars, radial

[identity]
text = "NULL"
subtitle = "AMBIENT SIGNAL"
secondary = ""
layout = "auto"       # center, top, bottom, top-left, top-right, bottom-left, bottom-right
visible = true
date = false
```

## Performance and compatibility

60 FPS is a ceiling. Identity, Rain, Inferno, and silent Spectrum update their motion at up to 36, 40, 30, and 24 frames per second respectively. Dimension, Hyperspace, and active Spectrum can use the full ceiling. Under load the renderer keeps the most recent scene state and finishes the VT sequence already in flight. Truecolor follows terminal capability as the window grows. Grids beyond 400×144 center the active area.

Use `--fps 30` for a balanced ceiling, `--eco` for 15 FPS, and `--fps adaptive` for automatic pacing. Use `--ascii` for basic color and ASCII glyphs, or set `NO_COLOR` for uncolored output.

[Measured CPU, terminal traffic, and emulator comparisons](docs/performance.md)

## Development and release

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/terminal_check.py
```

The Unix terminal checks and packaging scripts use Python 3.11 or later. GitHub Actions define native jobs for Apple Silicon and Intel macOS, GNU/Linux on x86-64 and ARM64, and Windows x86-64. Run **Build release artifacts** with the version from `Cargo.toml` to generate archives and checksums.

Identity takes visual cues from the portfolio boot sequence. Its cached text masks use Space Grotesk Bold under the SIL Open Font License. The terminal effects are implemented in Rust. [Portfolio reference](https://naitikjoshi.com.np/) · [Space Grotesk license](docs/licenses/space-grotesk.txt)

[MIT license](LICENSE)
