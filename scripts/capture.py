#!/usr/bin/env python3
"""Save a screenshot or asciicast from the real NULL PTY stream (Pillow and pyte)."""

import argparse
import codecs
import json
import os
from pathlib import Path
import select
import tempfile
import time

from PIL import Image, ImageDraw, ImageFont
import pyte

from benchmark import SCENES, grid
from terminal_check import Session


def screen_from(binary, scene, dimensions, seconds, palette=None, recording=None):
    width, height = dimensions
    screen = pyte.Screen(width, height)
    stream = pyte.ByteStream(screen)
    decoder = codecs.getincrementaldecoder("utf-8")("replace")
    color = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor")
    color.pop("NO_COLOR", None)
    marks = [dict(version=2, width=width, height=height, env={"TERM": color["TERM"]})]
    flags = [scene, "--no-audio"]
    if palette:
        flags += ["--theme", palette]
    with tempfile.TemporaryDirectory(prefix="null-capture-") as directory:
        env = dict(color, NULL_CONFIG=str(Path(directory) / "config.toml"))
        with Session(binary.resolve(), flags, env, width, height) as app:
            start = time.monotonic()
            while time.monotonic() - start < seconds:
                if select.select([app.master], [], [], 0.02)[0]:
                    data = os.read(app.master, 65536)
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
    image = Image.new("RGB", (screen.columns * step + 2 * margin, screen.lines * height + 2 * margin), "#070a0e")
    draw = ImageDraw.Draw(image)
    for y, row in screen.buffer.items():
        for x, cell in row.items():
            if not cell.data.strip():
                continue
            ink = f"#{cell.fg}" if len(cell.fg) == 6 else "#dce5e2"
            draw.text((margin + x * step, margin + y * height + baseline), cell.data, font=font, fill=ink, anchor="ls")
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
    p.add_argument("output", type=Path)
    args = p.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)

    if args.sheet:
        tiles = [as_image(screen_from(args.binary, scene, args.grid, args.seconds), args.font, 10)
                 for scene in SCENES]
        w, h = tiles[0].size
        gutter = 8
        label_h = 22
        image = Image.new("RGB", (w * 2 + gutter, 3 * (h + label_h) + 2 * gutter), "#111720")
        draw = ImageDraw.Draw(image)
        font = ImageFont.truetype(args.font, 13)
        for index, (scene, tile) in enumerate(zip(SCENES, tiles)):
            x = (index % 2) * (w + gutter)
            y = (index // 2) * (h + label_h + gutter)
            draw.text((x + 12, y + 4), scene.capitalize(), font=font, fill="#c8dad6")
            image.paste(tile, (x, y + label_h))
    else:
        image = as_image(screen_from(args.binary, args.scene, args.grid, args.seconds, args.palette, args.cast), args.font, 13)
    image.save(args.output, optimize=True)


if __name__ == "__main__":
    main()
