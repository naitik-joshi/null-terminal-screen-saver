# NULL

Six procedural scenes for your terminal, with your own identity text and optional system audio. Launch `null` for Identity in Acid at a 60 FPS target. Everything runs locally.

![NULL Identity in the Acid palette](docs/images/identity.png)

_Identity captured from the release binary's terminal output._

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

![Terminal captures of Rain, Spectrum, Dimension, Inferno, Hyperspace, and Identity](docs/images/scenes.png)

| Scene | What moves |
| --- | --- |
| **Identity** | Large ASCII type with character substitutions, restrained chromatic glitches, faint rain, and a travelling signal line. |
| **Rain** | Streams fall at different depths and speeds, with fading glyphs and occasional glitches. |
| **Spectrum** | Mirrored, upright, or radial frequency bands. A labeled ambient pattern takes over during silence or when capture is unavailable. |
| **Dimension** | A depth-shaded torus, sphere, and wireframe cube rotate in sequence. |
| **Inferno** | Upward heat diffusion and turbulence drive ASCII flames. Choose **Amber** for warm fire, **Ice** for blue, or a neon palette. |
| **Hyperspace** | Stars move through depth with radial trails and short warp bursts. |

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

60 FPS is the default target. Terminal output is paced separately, so dense scenes and large grids may present fewer frames while input stays responsive. The renderer centers its active area when the terminal exceeds 240 columns or 90 rows. Use `--ascii` for basic color and ASCII glyphs, or set `NO_COLOR` for uncolored output.

On the Apple M4, Identity averaged **59.2 FPS** in a large Ratty window that grew to 266×80. Rain averaged **39.3 FPS** and Inferno **20.5 FPS** in the same test. Across the PTY runs, NULL stayed near **6.1–6.5 MiB** of peak resident memory. [Benchmarks, fullscreen regression, and platform checks](docs/performance.md)

## Development and release

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/terminal_check.py
```

The Unix terminal checks and packaging scripts use Python 3.11 or later. GitHub Actions define native jobs for Apple Silicon and Intel macOS, GNU/Linux on x86-64 and ARM64, and Windows x86-64. Run **Build release artifacts** with the version from `Cargo.toml` to generate archives and checksums.

Identity takes visual cues from the portfolio boot sequence. Its effects, type grid, and scene implementations are original Rust code. [Portfolio reference](https://naitikjoshi.com.np/)

[MIT license](LICENSE)
