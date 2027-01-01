#!/usr/bin/env python3
"""Render scenes offline to PNG and estimate their cost (needs Pillow and numpy).

Each case is: name | arguments | grid | seconds,seconds | quiet or music | pointer | clicks
The pointer is "away", "sweep" or "x,y" as fractions. Clicks are "time,x,y;time,x,y".

    python3 scripts/stills.py out.png "halo | spectrum --style halo | 150x40 | 3,6 | music"
"""

import argparse
import os
from pathlib import Path
import struct
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw, ImageFont

QUARTERS = " ▘▝▀▖▌▞▛▗▚▐▜▄▙▟█"
LOWER = " ▁▂▃▄▅▆▇█"
LEFT = " ▏▎▍▌▋▊▉█"
FONT = "/System/Library/Fonts/Menlo.ttc"


def picture(path, cw, ch, gap):
    """Draw what the terminal shows. Terminal.app rounds rows up, which leaves
    block glyphs a pixel short at the top, and `gap` is that pixel."""
    data = path.read_bytes()
    w, h = struct.unpack_from("<HH", data)
    cells = np.frombuffer(data, dtype=np.dtype([("glyph", "<u4"), ("ink", "u1", 3), ("paper", "u1", 3)]),
                          offset=4).reshape(h, w)
    image = Image.fromarray(np.repeat(np.repeat(cells["paper"], ch, 0), cw, 1))
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype(FONT, round(ch * 0.82))
    baseline = round(ch * 0.78)
    for y in range(h):
        for x in range(w):
            glyph = chr(cells["glyph"][y, x])
            if glyph == " ":
                continue
            ink = tuple(int(v) for v in cells["ink"][y, x])
            left, top = x * cw, y * ch
            if glyph in QUARTERS:
                mask = QUARTERS.index(glyph)
                for bit in range(4):
                    if mask >> bit & 1:
                        qx, qy = left + (bit & 1) * (cw // 2), top + (bit >> 1) * (ch // 2)
                        short = gap if bit < 2 else 0
                        draw.rectangle((qx, qy + short, qx + cw // 2 - 1, qy + ch // 2 - 1), fill=ink)
            elif glyph in LOWER:
                draw.rectangle((left, top + ch - ch * LOWER.index(glyph) // 8, left + cw - 1, top + ch - 1), fill=ink)
            elif glyph in LEFT:
                draw.rectangle((left, top + gap, left + cw * LEFT.index(glyph) // 8 - 1, top + ch - 1), fill=ink)
            elif 0x2800 <= ord(glyph) <= 0x28FF:
                for bit, (dx, dy) in enumerate(((0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3))):
                    if (ord(glyph) - 0x2800) >> bit & 1:
                        px, py = left + cw * (1 + 2 * dx) // 4, top + ch * (1 + 2 * dy) // 8
                        draw.ellipse((px - 1, py - 1, px + 1, py + 1), fill=ink)
            else:
                draw.text((left, top + baseline), glyph, font=font, fill=ink, anchor="ls")
    return image


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("output", type=Path, help="PNG to write")
    parser.add_argument("case", nargs="+")
    parser.add_argument("--columns", type=int, default=2)
    parser.add_argument("--cell", type=int, default=8, help="cell width in pixels; cells are twice as tall")
    parser.add_argument("--gap", type=int, default=1, help="pixels that block glyphs fall short by")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="null-lab-") as folder:
        env = dict(os.environ, NULL_LAB_OUT=folder, NULL_LAB_CASES="\n".join(args.case),
                   CARGO_PROFILE_TEST_OPT_LEVEL="2")
        run = subprocess.run(["cargo", "test", "-q", "--locked", "lab::play", "--", "--ignored"],
                             env=env, capture_output=True, text=True)
        if run.returncode:
            raise SystemExit(run.stdout[-3000:] + run.stderr[-3000:])
        print((Path(folder) / "summary.txt").read_text(), end="")
        rows = Path(folder) / "rows.txt"
        if rows.exists():
            print("colour runs in each row:", rows.read_text())
        names = [case.split("|")[0].strip() for case in args.case]
        found = [path for name in names for path in sorted(Path(folder).glob(f"{name}-*.cells"))]
        tiles = [picture(path, args.cell, args.cell * 2, args.gap) for path in found]
    columns = min(args.columns, len(tiles))
    rows = [tiles[i:i + columns] for i in range(0, len(tiles), columns)]
    gap = 10
    width = max(sum(t.width for t in row) + gap * (len(row) - 1) for row in rows)
    sheet = Image.new("RGB", (width, sum(max(t.height for t in row) for row in rows) + gap * (len(rows) - 1)), "#2a2d35")
    y = 0
    for row in rows:
        x = 0
        for tile in row:
            sheet.paste(tile, (x, y))
            x += tile.width + gap
        y += max(t.height for t in row) + gap
    args.output.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.output, optimize=True)


if __name__ == "__main__":
    main()
