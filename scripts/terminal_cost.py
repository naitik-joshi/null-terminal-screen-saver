#!/usr/bin/env python3
"""Compare equivalent ANSI paints in a visible terminal against its own idle window."""
import argparse
import json
import math
import os
from pathlib import Path
import time

from benchmark import counters, differences, pid_of, visible_emulator, write_stdout


def paint(style, width, height, phase):
    data = bytearray()
    for y in range(height):
        data.extend(f"\x1b[{y+2};2H".encode())
        for x in range(0, width, 8):
            tone = 236 + (int(x / 8 + y / 2 + phase) % 16)
            if style == "positioned":
                data.extend(f"\x1b[{y+2};{x+2}H".encode())
            if style in ("spaces", "positioned"):
                data.extend(f"\x1b[48;5;{tone}m        ".encode())
            elif style == "blocks":
                data.extend(f"\x1b[38;5;{tone}m".encode() + "█".encode() * 8)
            else:
                data.extend(
                    f"\x1b[38;5;{tone};48;5;{tone}m".encode() + "▀".encode() * 8
                )
    return bytes(data)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--seconds", type=int, default=8)
    p.add_argument("--out", required=True, type=Path)
    args = p.parse_args()
    if not os.isatty(1) or args.seconds < 2:
        p.error("run in a visible terminal with at least two seconds per case")
    grid = os.get_terminal_size()
    w, h = min(160, grid.columns - 2) // 8 * 8, min(34, grid.lines - 3)
    if w < 8 or h < 1:
        p.error("window too small")
    emulator, ws = visible_emulator(), pid_of("WindowServer")
    rows = []
    write_stdout(b"\x1b[?1049h\x1b[?25l")
    try:
        for style in (
            "idle",
            "spaces",
            "blocks",
            "halves",
            "positioned",
            "positioned",
            "halves",
            "blocks",
            "spaces",
            "idle",
        ):
            frames = (
                [paint(style, w, h, i) for i in range(16)] if style != "idle" else []
            )
            write_stdout(b"\x1b[0m\x1b[2J")
            if frames:
                write_stdout(frames[0])
            time.sleep(1)
            start = counters(emulator, ws)
            origin = time.monotonic()
            sent = count = 0
            while (elapsed := time.monotonic() - origin) < args.seconds:
                slot = math.floor(elapsed * 60)
                if frames:
                    frame = frames[slot % len(frames)]
                    write_stdout(frame)
                    sent += len(frame)
                    count += 1
                deadline = origin + (slot + 1) / 60 if frames else origin + args.seconds
                time.sleep(max(0, deadline - time.monotonic()))
            elapsed = time.monotonic() - origin
            rows.append(
                dict(
                    style=style,
                    draws_s=count / elapsed,
                    kib_s=sent / elapsed / 1024,
                    **differences(start, counters(emulator, ws), elapsed),
                )
            )
            args.out.write_text(
                json.dumps(dict(grid=list(grid), painted=[w, h], cases=rows), indent=2)
                + "\n"
            )
    finally:
        write_stdout(b"\x1b[0m\x1b[?25h\x1b[?1049l")


if __name__ == "__main__":
    main()
