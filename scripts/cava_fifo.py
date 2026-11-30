#!/usr/bin/env python3
"""Verify an installed CAVA's raw stdout with synthetic PCM, without using an audio device."""

import argparse
import math
import os
from pathlib import Path
import re
import select
import shutil
import struct
import subprocess
import tempfile
import threading
import time

RATE = 44_100
CHUNK = 882
BANDS = 32


def feed(path, stop, began):
    while not stop.is_set():
        try:
            pipe = os.open(path, os.O_WRONLY | os.O_NONBLOCK)
            break
        except OSError:
            stop.wait(0.02)
    else:
        return

    try:
        began.append(time.monotonic())
        for block in range(300):
            if stop.is_set():
                return
            freq = 0 if block < 50 or block >= 250 else 240 if block < 150 else 2400
            pcm = []
            for sample in range(CHUNK):
                phase = (block * CHUNK + sample) * math.tau * freq / RATE
                value = round(math.sin(phase) * 12_000) if freq else 0
                pcm.extend((value, value))
            data = memoryview(struct.pack("<" + "h" * (CHUNK * 2), *pcm))
            while data and not stop.is_set():
                if select.select([], [pipe], [], 0.1)[1]:
                    try:
                        data = data[os.write(pipe, data):]
                    except BlockingIOError:
                        continue
            until = began[0] + (block + 1) * CHUNK / RATE
            stop.wait(max(0, until - time.monotonic()))
        stop.wait()
    except BrokenPipeError:
        pass
    finally:
        os.close(pipe)


def check(cava, directory):
    fifo = directory / "pcm"
    os.mkfifo(fifo, 0o600)
    config = directory / "cava.ini"
    config.write_text(f"""[general]
bars={BANDS}
framerate=30
autosens=0
sensitivity=100
[input]
method=fifo
source={fifo}
sample_rate={RATE}
sample_bits=16
[output]
method=raw
raw_target=/dev/stdout
data_format=ascii
ascii_max_range=1000
channels=mono
[smoothing]
noise_reduction=0
""")
    stderr = directory / "stderr"
    with stderr.open("wb") as errors:
        child = subprocess.Popen([cava, "-p", config], stdin=subprocess.DEVNULL,
                                 stdout=subprocess.PIPE, stderr=errors,
                                 env=dict(os.environ, XDG_CONFIG_HOME=str(directory)))
        stop = threading.Event()
        began = []
        writer = threading.Thread(target=feed, args=(fifo, stop, began))
        writer.start()
        output = b""
        tones = [[], [], [], []]
        deadline = time.monotonic() + 9
        try:
            while time.monotonic() < deadline and child.poll() is None:
                if select.select([child.stdout], [], [], 0.08)[0]:
                    output += os.read(child.stdout.fileno(), 16_384)
                    rows = output.split(b"\n")
                    output = rows.pop()
                    if began:
                        t = time.monotonic() - began[0]
                        band = 0 if t < 0.8 else 1 if 1.4 < t < 2.7 else 2 if 3.4 < t < 4.7 else 3 if t > 5.8 else None
                        if band is not None:
                            for line in rows:
                                if re.fullmatch(rb"(?:[0-9]{1,4};){32}\r?", line):
                                    tones[band].append(tuple(map(int, line.strip().split(b";")[:-1])))
                if began and time.monotonic() - began[0] > 7:
                    break
        finally:
            stop.set()
            writer.join(timeout=2)
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
    if not all(tones):
        raise RuntimeError(f"CAVA did not emit all expected raw phases. {stderr.read_text()}")
    peaks = [max(max(row) for row in phase) for phase in tones]
    dominant = [max(range(BANDS), key=lambda i: sum(row[i] for row in phase)) for phase in tones[1:3]]
    assert peaks[0] < peaks[1] and peaks[3] < peaks[2] and dominant[0] < dominant[1], (peaks, dominant)
    return [len(phase) for phase in tones], peaks, dominant


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("cava", default=shutil.which("cava"), nargs="?")
    args = cli.parse_args()
    if not args.cava:
        cli.error("CAVA is missing from PATH")
    print(subprocess.check_output([args.cava, "-v"], text=True).strip(), flush=True)
    with tempfile.TemporaryDirectory(prefix="null-cava-fifo-") as path:
        counts, peaks, bands = check(args.cava, Path(path))
    print(f"Valid 32-band frames by phase {counts}")
    print(f"Peak raw levels in silence, 240 Hz, 2400 Hz, silence {peaks}")
    print(f"Dominant band indexes for the two tones {bands}")
