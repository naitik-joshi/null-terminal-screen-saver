# System audio

NULL runs CAVA as an optional local subprocess. It supplies its own temporary configuration and sets CAVA's configuration home to that same private directory so CAVA's generated themes and shaders stay there. The pipe carries 32 mono frequency bands at 30 updates per second. Each ASCII frame contains integers from 0 to 1000, separated by semicolons and terminated by a newline. NULL smooths the bands, estimates transients from bass energy, and fades between silence and playback. Spectrum labels its independent ambient animation when playback is unavailable.

| Platform | Capture method | Setup |
| --- | --- | --- |
| macOS 14.2+ | Core Audio system tap | Use CAVA 1.0+ built with tap support. Under System Settings → Privacy & Security → Screen & System Audio Recording, add the terminal app to **System Audio Recording Only** if required. Reopen the terminal after changing its permission. Some CAVA builds open this Settings page when permission is missing. |
| macOS with an existing virtual loopback | Named Core Audio device | Route playback through an existing virtual output. Set `audio_input = "loopback"` and `loopback_device = "BlackHole 2ch"` at the top of NULL's TOML file. BlackHole, Soundflower, Background Music, and Loopback Audio are recognized. |
| Linux | PipeWire sink monitor or PulseAudio default sink monitor | Enable the corresponding input in the installed CAVA build. NULL tries PipeWire with CAVA 1.0+ and then PulseAudio. Set `audio_input = "pulse"` to select the PulseAudio path explicitly. |
| Windows | WASAPI default playback loopback | Put the console build of CAVA 1.0+ on PATH. Use Windows Terminal or another VT-compatible terminal. |

Run `null doctor` to see the CAVA executable, version, configured capture method, and configuration path. Press **H** to show the live audio status. Press **A** to stop capture or retry it after changing permissions or restarting an audio service. Run `null --no-audio` to start in ambient mode.

## Capture implementation

A subprocess fixture exercises the stdout pipe and verifies playback-state transitions, cleanup on toggle and exit, and isolation of the generated configuration. Linux and Windows hardware playback paths still need a live test.

The Core Audio tap setup follows [CAVA 1.0.0's tap implementation](https://github.com/karlstav/cava/blob/1.0.0/input/coreaudio_tap.m) and [Apple's Core Audio tap documentation](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps). Output and capture defaults were checked against [CAVA's example config](https://github.com/karlstav/cava/blob/1.0.0/example_files/config), [raw output source](https://github.com/karlstav/cava/blob/1.0.0/output/raw.c), [PipeWire input](https://github.com/karlstav/cava/blob/1.0.0/input/pipewire.c), [PulseAudio input](https://github.com/karlstav/cava/blob/1.0.0/input/pulse.c), and [Windows input](https://github.com/karlstav/cava/blob/1.0.0/input/winscap.c).

## Overhaul verification

Homebrew CAVA 1.0.0 was installed on the Apple M4. Binary inspection confirmed that it links the Core Audio process-tap API and includes the compiled `input_coreaudio_tap` entry point.

A hardware playback probe is pending approval for macOS System Audio Recording. The approval check blocked the command because starting the tap can request sensitive permission. The verified capture path remains limited to an offline test with a temporary FIFO and synthetic PCM. The installed CAVA returned valid 32-band frames, zero peaks during both silent intervals, and dominant bands 9 and 24 for 240 Hz and 2,400 Hz respectively. Band indexes start at zero.

```sh
python3 scripts/cava_fifo.py
```

The regression suite also compares each scene against an active synthetic band signal and exercises silence recovery and subprocess cleanup. [CPU measurements and test scope](performance.md)
