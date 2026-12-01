#!/usr/bin/env python3
"""Save a screenshot or asciicast from the real NULL PTY stream (Pillow and pyte)."""

import argparse
import codecs
import json
import os
from pathlib import Path
import re
import select
import sys
import tempfile
import time

from PIL import Image, ImageDraw, ImageFont
import pyte

from benchmark import SCENES, grid
from terminal_check import Session

STYLES = ("bars", "mirror", "ribbon", "halo", "terrain")
BACKDROP = re.compile(rb"\x1b\[48;2;(\d+);(\d+);(\d+)m")


def screen_from(binary, scene, dimensions, seconds, palette=None, recording=None,
                style=None, fixture=False, clock_style=None, system_audio=False):
    width, height = dimensions
    screen = pyte.Screen(width, height)
    stream = pyte.ByteStream(screen)
    decoder = codecs.getincrementaldecoder("utf-8")("replace")
    color = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor")
    color.pop("NO_COLOR", None)
    marks = [dict(version=2, width=width, height=height, env={"TERM": color["TERM"]})]
    flags = [scene, "--audio-setup" if fixture or system_audio else "--no-audio"]
    if style:
        flags += ["--style", style, "--spectrum-color", "frequency"]
    if clock_style:
        flags += ["--clock-style", clock_style]
    if palette:
        flags += ["--theme", palette]
    with tempfile.TemporaryDirectory(prefix="null-capture-") as directory:
        folder = Path(directory)
        config = folder / "config.toml"
        config.write_text("cycle = false\nvariant_cycle = false\n")
        env = dict(color, NULL_CONFIG=str(config))
        if fixture:
            cava = folder / "cava"
            cava.write_text(f"#!{sys.executable}\n" + """import math, sys, time
if "-v" in sys.argv:
    print("cava 1.0.0")
    sys.exit()
start = time.monotonic()
while True:
    tick = time.monotonic() - start
    bands = []
    for band in range(32):
        x = band / 31
        bass = (0.18 + 0.24 * abs(math.sin(tick * 2.8))) * math.exp(-x * 18)
        sweep = (0.14 + 0.10 * math.cos(tick * 1.79 + band)) * math.exp(-((x - 0.34) * 4)**2)
        treble = (0.008 + 0.055 * math.sin(tick * 1.8 + x * 12)**2) * math.exp(-((x - 0.79) * 5)**2)
        bands.append(int((bass + sweep + treble) * 1000))
    print(";".join(map(str, bands)) + ";", flush=True)
    time.sleep(1 / 30)
""")
            cava.chmod(0o700)
            env["PATH"] = str(folder) + os.pathsep + env.get("PATH", "")
        initial = b""
        screen.backdrop = "#070a0e"
        with Session(binary.resolve(), flags, env, width, height) as app:
            start = time.monotonic()
            while time.monotonic() - start < seconds:
                if select.select([app.master], [], [], 0.02)[0]:
                    data = os.read(app.master, 65536)
                    if len(initial) < 640:
                        initial += data[: 640 - len(initial)]
                        if match := BACKDROP.search(initial):
                            screen.backdrop = "#" + "".join(f"{int(channel):02x}" for channel in match.groups())
                            initial = initial.ljust(640)
                    stream.feed(data)
                    if recording and (chunk := decoder.decode(data)):
                        marks.append([round(time.monotonic() - start, 4), "o", chunk])
            closing = app.quit_with()
            if recording and (chunk := decoder.decode(closing, final=True)):
                marks.append([round(time.monotonic() - start, 4), "o", chunk])
    if recording:
        recording.write_text("\n".join(json.dumps(row, ensure_ascii=False) for row in marks) + "\n")
    return screen


def as_image(screen, font_path, font_size):
    font = ImageFont.truetype(font_path, font_size)
    step = round(font.getlength("M"))
    height = font_size + 3
    baseline = font.getmetrics()[0]
    margin = 18
    background = screen.backdrop
    image = Image.new("RGB", (screen.columns * step + 2 * margin, screen.lines * height + 2 * margin), background)
    draw = ImageDraw.Draw(image)

    def rgb(value, fallback):
        if len(value) == 6 and all(c in "0123456789abcdef" for c in value):
            return f"#{value}"
        return fallback

    for y, row in screen.buffer.items():
        for x, cell in row.items():
            left, top = margin + x * step, margin + y * height
            paper = rgb(cell.bg, background)
            if paper != background:
                draw.rectangle((left, top, left + step - 1, top + height - 1), fill=paper)
            if not cell.data.strip():
                continue
            ink = rgb(cell.fg, "#dce5e2")
            ch = cell.data[0]
            if ch in "▀▄█":
                high = top + (height // 2 if ch == "▄" else 0)
                low = top + (height // 2 if ch == "▀" else height)
                draw.rectangle((left, high, left + step - 1, low - 1), fill=ink)
            elif 0x2800 <= ord(ch) <= 0x28FF:
                for bit, (dx, dy) in enumerate(((0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3))):
                    if (ord(ch) - 0x2800) & (1 << bit):
                        draw.point((left + step * (1 + dx) // 3, top + height * (1 + dy) // 5), fill=ink)
            else:
                draw.text((left, top + baseline), cell.data, font=font, fill=ink, anchor="ls")
    return image


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, default=Path("target/release/null"))
    p.add_argument("--grid", type=grid, default=(104, 32))
    p.add_argument("--scene", choices=SCENES, default="identity")
    p.add_argument("--seconds", type=float, default=2.8)
    p.add_argument("--font", default="/System/Library/Fonts/Menlo.ttc")
    p.add_argument("--palette")
    p.add_argument("--cast", type=Path)
    p.add_argument("--sheet", action="store_true")
    p.add_argument("--style", choices=STYLES)
    p.add_argument("--clock-style", choices=("compact", "large", "flip", "analog", "retro-digital", "outline"))
    p.add_argument("--spectrum-styles", action="store_true",
                   help="capture all Spectrum styles with clearly synthetic frequency input")
    audio = p.add_mutually_exclusive_group()
    audio.add_argument("--system-audio", action="store_true", help="visualize real playback through the configured CAVA backend")
    audio.add_argument("--fixture-bands", action="store_true",
                   help="use deterministic test bands instead of system playback")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    if args.system_audio and args.spectrum_styles:
        p.error("--spectrum-styles uses fixture bands; choose a single style for real playback")
    args.output.parent.mkdir(parents=True, exist_ok=True)

    if args.sheet or args.spectrum_styles:
        headings = SCENES if args.sheet else STYLES
        tiles = [as_image(screen_from(args.binary, label if args.sheet else "spectrum",
                 args.grid, args.seconds, args.palette,
                 style=None if args.sheet else label,
                 fixture=args.spectrum_styles or args.fixture_bands,
                 clock_style=args.clock_style, system_audio=args.system_audio), args.font, 10)
                 for label in headings]
        w, h = tiles[0].size
        gutter = 8
        label_h = 22
        rows = (len(tiles) + 1) // 2
        image = Image.new("RGB", (w * 2 + gutter, rows * (h + label_h) + (rows - 1) * gutter), "#111720")
        draw = ImageDraw.Draw(image)
        font = ImageFont.truetype(args.font, 13)
        for index, (scene, tile) in enumerate(zip(headings, tiles)):
            x = (index % 2) * (w + gutter)
            y = (index // 2) * (h + label_h + gutter)
            draw.text((x + 12, y + 4), scene.capitalize(), font=font, fill="#c8dad6")
            image.paste(tile, (x, y + label_h))
    else:
        image = as_image(screen_from(args.binary, args.scene, args.grid, args.seconds, args.palette,
                                     args.cast, args.style, args.fixture_bands, args.clock_style, args.system_audio), args.font, 13)
    image.save(args.output, optimize=True)


if __name__ == "__main__":
    main()
