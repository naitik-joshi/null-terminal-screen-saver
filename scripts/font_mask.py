#!/usr/bin/env python3
"""Regenerate NULL's packed display masks using Space Grotesk Bold and Pillow."""

import argparse
from math import ceil
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HEIGHT = 55
BASELINE = 43
CHARACTERS = range(32, 127)


def atlas(font_path):
    font = ImageFont.truetype(font_path, 58)
    widths = bytearray()
    masks = bytearray()
    for char in map(chr, CHARACTERS):
        left, _, right, _ = font.getbbox(char, anchor="ls")
        origin = max(0, -left)
        width = max(1, ceil(font.getlength(char)) + origin, right + origin)
        widths.append(width)
        image = Image.new("L", (width, HEIGHT))
        ImageDraw.Draw(image).text((origin, BASELINE), char, fill=255, font=font, anchor="ls")
        for y in range(HEIGHT):
            for x in range(0, width, 4):
                masks.append(sum(
                    ((image.getpixel((x + lane, y)) * 3 + 127) // 255) << (2 * lane)
                    for lane in range(min(4, width - x))
                ))
    return widths + masks


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("font", type=Path)
    p.add_argument("--output", type=Path, default=Path("src/identity_atlas.bin"))
    args = p.parse_args()
    args.output.write_bytes(atlas(str(args.font)))
