# System audio

NULL runs CAVA as an optional local subprocess. It supplies its own temporary configuration and sets CAVA's configuration home to that same private directory so CAVA's generated themes and shaders stay there. The pipe carries 32 mono frequency bands at 30 updates per second. Each ASCII frame contains integers from 0 to 1000, separated by semicolons and terminated by a newline. NULL smooths the bands, estimates transients from bass energy, and fades between silence and playback. Spectrum labels its independent ambient animation when playback is unavailable.

| Platform | Capture method | Setup |
| --- | --- | --- |
| macOS 14.2+ | Core Audio system tap | Use CAVA 1.0+ built with tap support. Under System Settings → Privacy & Security → Screen & System Audio Recording, add the terminal app to **System Audio Recording Only** if required. Reopen the terminal after changing its permission. Some CAVA builds open this Settings page when permission is missing. |
| macOS with an existing virtual loopback | Named Core Audio device | Route playback through an existing virtual output. Set `audio_input = "loopback"` and `loopback_device = "BlackHole 2ch"` at the top of NULL's TOML file. BlackHole, Soundflower, Background Music, and Loopback Audio are recognized. |
| Linux | PipeWire sink monitor or PulseAudio default sink monitor | Enable the corresponding input in the installed CAVA build. NULL tries PipeWire with CAVA 1.0+ and then PulseAudio. Set `audio_input = "pulse"` to select the PulseAudio path explicitly. |
| Windows | WASAPI default playback loopback | Put the console build of CAVA 1.0+ on PATH. Use Windows Terminal or another VT-compatible terminal. |

Run `null doctor` to check the binary path, version, capture source and setup state. On macOS, grant your terminal **System Audio Recording Only**, then press **Ctrl+A** in NULL's settings to try the tap. **Ctrl+S** saves this choice for subsequent launches. `null spectrum --audio-setup` retries for one session. An unconfigured install stays ambient. The CAVA 1.0.0 child itself may open System Settings if its permission has been revoked after setup. Grant access to the terminal that launches NULL and use the explicit retry after changing permission.

The settings panel and optional HUD report setup required, unavailable CAVA, unsupported backend, permission errors, failure, waiting, live audio, or disconnection. NULL reads a bounded diagnostic from CAVA and does not retry an exhausted backend in a loop. Press **A** to toggle audio outside settings. Run `null --no-audio` to disable capture for a launch. CAVA is found on PATH and in standard Homebrew binary locations.

## Capture implementation

A subprocess fixture exercises the stdout pipe and verifies playback-state transitions, cleanup on toggle and exit, and isolation of the generated configuration. Linux and Windows hardware playback paths still need a live test.

The Core Audio tap setup follows [CAVA 1.0.0's tap implementation](https://github.com/karlstav/cava/blob/1.0.0/input/coreaudio_tap.m) and [Apple's Core Audio tap documentation](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps). Output and capture defaults were checked against [CAVA's example config](https://github.com/karlstav/cava/blob/1.0.0/example_files/config), [raw output source](https://github.com/karlstav/cava/blob/1.0.0/output/raw.c), [PipeWire input](https://github.com/karlstav/cava/blob/1.0.0/input/pipewire.c), [PulseAudio input](https://github.com/karlstav/cava/blob/1.0.0/input/pulse.c), and [Windows input](https://github.com/karlstav/cava/blob/1.0.0/input/winscap.c).

## Verification

The user verified actual system playback in Terminal.app with Homebrew CAVA 1.0.0 and macOS System Audio Recording Only permission. A separate CLI-runner tap probe reported a permission error in its own launch context, before test playback started. Automated checks use the installed CAVA's FIFO input with generated PCM to validate the 32-band transport, and exercise synthetic audio and silence in NULL. No virtual driver is required for the Terminal.app setup.

```sh
python3 scripts/cava_fifo.py
```

[CPU measurements and test scope](performance.md)
