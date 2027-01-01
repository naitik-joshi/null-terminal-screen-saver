#!/usr/bin/env python3
"""Measure NULL's PTY traffic and process load, optionally in a visible emulator."""

import argparse
from contextlib import contextmanager
import json
import math
import os
from pathlib import Path
import re
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import termios
import time
import tty

from terminal_check import LEAVE, Session

SCENES = (
    "identity", "rain", "inferno", "dimension", "spectrum",
    "orbit", "galaxy", "singularity", "records", "worlds",
)


def process_stats(pid):
    if pid is None:
        return None
    result = subprocess.run(
        ["ps", "-p", str(pid), "-o", "time=,rss="], capture_output=True, text=True
    )
    values = result.stdout.split()
    if len(values) != 2:
        return None
    cpu = 0.0
    for part in values[0].replace("-", ":").split(":"):
        cpu = cpu * 60 + float(part)
    return cpu, int(values[1]) / 1024


def pid_of(name, parent=None):
    flags = ["-P", str(parent)] if parent is not None else []
    result = subprocess.run(["pgrep", *flags, "-x", name], capture_output=True, text=True)
    pids = result.stdout.split()
    if len(pids) == 1:
        return int(pids[0])
    listing = subprocess.run(
        ["/bin/ps", "-axo", "pid=,ppid=,comm="], capture_output=True, text=True
    )
    found = []
    for line in listing.stdout.splitlines():
        parts = line.split(None, 2)
        if len(parts) == 3 and Path(parts[2]).name.casefold() == name.casefold():
            if parent is None or int(parts[1]) == parent:
                found.append(int(parts[0]))
    return found[0] if len(found) == 1 else None


def visible_emulator():
    known = {"terminal", "ghostty", "ratty", "iterm2", "wezterm-gui", "alacritty", "kitty"}
    pid = os.getppid()
    for _ in range(12):
        row = subprocess.run(
            ["/bin/ps", "-p", str(pid), "-o", "ppid=,comm="], capture_output=True, text=True
        ).stdout.strip().split(None, 1)
        if len(row) != 2 or int(row[0]) <= 1:
            break
        if Path(row[1]).name.casefold() in known:
            return pid
        pid = int(row[0])
    program = os.environ.get("TERM_PROGRAM", "")
    return pid_of("Terminal" if program == "Apple_Terminal" else program) if program else None


def counters(emulator, windowserver, app=None, cava=None):
    return {
        name: process_stats(pid)
        for name, pid in (("emulator", emulator), ("windowserver", windowserver),
                          ("app", app), ("cava", cava))
        if pid is not None
    }


def differences(start, end, seconds):
    result = {}
    for name, first in start.items():
        last = end.get(name)
        if first and last:
            result[name + "_cpu"] = round((last[0] - first[0]) * 100 / seconds, 3)
            result[name + "_rss_mib"] = round(last[1], 3)
    return result


def gpu_sample(enabled):
    if enabled and sys.platform == "darwin":
        result = subprocess.run(
            ["/usr/sbin/ioreg", "-r", "-d", "1", "-w0", "-c", "AGXAccelerator"],
            capture_output=True, text=True
        )
        match = re.search(r'"Device Utilization %"\s*=\s*(\d+)', result.stdout)
        if match:
            return int(match[1])


def write_stdout(data):
    while data:
        data = data[os.write(sys.stdout.fileno(), data):]


@contextmanager
def visible_input(visible):
    if not visible:
        yield None
        return
    fd = sys.stdin.fileno()
    original = termios.tcgetattr(fd)
    tty.setraw(fd)
    try:
        yield fd
    finally:
        try:
            write_stdout(b"\x18\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?1006l")
            termios.tcflush(fd, termios.TCIFLUSH)
        finally:
            termios.tcsetattr(fd, termios.TCSANOW, original)


def fixture_path(folder):
    cava = folder / "cava"
    cava.write_text(f"#!{sys.executable}\n" + """import math, sys, time
if "-v" in sys.argv:
    print("cava 1.0.0")
    sys.exit()
start = time.monotonic()
while True:
    tick = time.monotonic() - start
    bands = []
    for band in range(64):
        x = band / 63
        bass = (0.18 + 0.24 * abs(math.sin(tick * 2.8))) * math.exp(-x * 18)
        sweep = (0.14 + 0.10 * math.cos(tick * 1.79 + band)) * math.exp(-((x - 0.34) * 4)**2)
        treble = (0.008 + 0.055 * math.sin(tick * 1.8 + x * 12)**2) * math.exp(-((x - 0.79) * 5)**2)
        bands.append(int((bass + sweep + treble) * 1000))
    print(";".join(map(str, bands)) + ";", flush=True)
    time.sleep(1 / 30)
""")
    cava.chmod(0o700)
    return str(folder) + os.pathsep + os.environ.get("PATH", "")


def sample(binary, work, scene, fps, size, audio, args):
    width, height = size
    report = work / "frames.json"
    report.unlink(missing_ok=True)
    env = dict(os.environ, NULL_CONFIG=str(work / "config.toml"),
               NULL_FRAME_REPORT=str(report), NULL_FRAME_WARMUP=str(args.warmup))
    env.pop("NO_COLOR", None)
    if args.fixture_bands:
        env["PATH"] = fixture_path(work)
    if not args.visible:
        env.update(TERM="xterm-256color", COLORTERM="truecolor")
    if args.indexed:
        env.pop("COLORTERM", None)
    flags = [scene, "--fps", str(fps)]
    if args.theme and scene in SCENES:
        flags += ["--theme", args.theme]
    if scene == "spectrum" and args.style:
        flags += ["--style", args.style]
    if not audio:
        flags.append("--no-audio")
    if scene == "cacafire":
        env["CACA_DRIVER"] = "ncurses"
    if scene == "cmatrix":
        flags = ["-u", str(max(1, round(100 / fps)))]
    elif scene == "cacafire":
        flags = []
    with Session(binary, flags, env, width, height) as app, visible_input(args.visible) as input_fd:
        read_fds = [app.master] if input_fd is None else [app.master, input_fd]
        window = None
        started = time.monotonic()
        measured_from = None
        quit_at = None
        reading_bytes = 0
        remaining = b""
        gpu = []
        gpu_due = 0
        first_frame = None
        interrupted = False
        invalid = False
        input_bytes = 0
        pointer_events = 0
        next_pointer = started
        while True:
            now = time.monotonic()
            if quit_at is None and app.process.poll() is not None:
                raise RuntimeError(f"{scene} exited before completing its sample")
            if scene in SCENES and first_frame is None and now-started > 15:
                raise RuntimeError(f"{scene} produced no painted frame in 15 seconds")
            if measured_from is None and (interrupted or (first_frame is not None or scene not in SCENES)
                    and now - started >= args.warmup + (first_frame or 0)/1000):
                cava = pid_of("cava", app.process.pid) if audio else None
                start = counters(args.emulator_pid, args.windowserver_pid, app.process.pid, cava)
                measured_from = time.monotonic()
                window = os.get_terminal_size() if args.visible else None
            if measured_from is not None and quit_at is None:
                if args.visible:
                    invalid |= os.get_terminal_size() != window
                if now >= gpu_due:
                    device = gpu_sample(args.gpu)
                    if device is not None:
                        gpu.append(device)
                    gpu_due = now + 4
                if now - measured_from >= args.seconds or interrupted:
                    quit_at = now
                    end = counters(args.emulator_pid, args.windowserver_pid, app.process.pid, cava)
                    app.send(b"q")
                    if scene in ("cmatrix", "cacafire"):
                        app.process.send_signal(signal.SIGTERM)
            if (args.pointer_sweep and scene in SCENES and quit_at is None
                    and first_frame is not None and now >= next_pointer):
                phase = (now - started) * 1.8
                x = int(width * (0.50 + 0.35 * math.sin(phase)))
                middle, reach = (0.49, 0.39) if scene == "singularity" else (0.72, 0.13)
                y = int(height * (middle + reach * math.cos(phase * 0.83)))
                app.send(f"\x1b[<35;{x + 1};{y + 1}M".encode())
                next_pointer = now + 0.032
                pointer_events += int(measured_from is not None)
            readable = select.select(read_fds, [], [], 0.035)[0]
            if input_fd is not None and input_fd in readable:
                keys = os.read(input_fd, 4096)
                if b"\x03" in keys or keys.lower() == b"q":
                    interrupted = True
                elif keys and quit_at is None and first_frame is not None:
                    app.send(keys)
                    if measured_from is not None:
                        input_bytes += len(keys)
            if app.master in readable:
                data = os.read(app.master, 65536)
                if first_frame is None and re.search(rb"\x1b\[\d+;\d+H", remaining + data):
                    first_frame = (time.monotonic() - started) * 1000
                if args.visible:
                    write_stdout(data)
                if measured_from is not None and quit_at is None:
                    reading_bytes += len(data)
                if LEAVE in remaining + data and quit_at is not None:
                    break
                remaining = data[-len(LEAVE):]
            if quit_at is not None and (app.process.poll() is not None or now - quit_at > 3):
                break
        if app.process.poll() is None:
            app.process.wait(timeout=3)
        if app.process.returncode != 0 and scene in SCENES:
            raise RuntimeError(f"NULL exited with status {app.process.returncode}")
    if interrupted:
        raise KeyboardInterrupt
    if invalid:
        raise RuntimeError("Outer terminal resized during measurement. Repeat with a stable window.")
    wall = quit_at - measured_from
    row = json.loads(report.read_text()) if report.exists() else {}
    row.update(audio_source="fixture" if args.fixture_bands else "system" if audio else "off",
               scene=scene, requested_fps=fps, columns=width, rows=height, audio=audio,
               measured_seconds=round(wall, 3), pty_bytes=reading_bytes,
               pty_kib_s=round(reading_bytes / wall / 1024, 3), input_bytes=input_bytes,
               synthetic_pointer_events=pointer_events, spectrum_style=args.style if scene == "spectrum" else None)
    if first_frame is not None:
        row["first_frame_ms"] = round(first_frame, 2)
    row.update(differences(start, end, wall))
    if "cava_cpu" in row:
        row["combined_cpu"] = row["app_cpu"] + row["cava_cpu"]
        row["combined_rss_mib"] = row["app_rss_mib"] + row["cava_rss_mib"]
    if gpu:
        row["gpu_samples_pct"] = gpu
    return row


def idle(args, size):
    # Use the same alternate screen and physical grid as the animation cases.
    # Cursor stays hidden so a blinking shell cursor cannot skew the baseline.
    write_stdout(b"\x1b[?1049h\x1b[?25l\x1b[48;5;233m\x1b[2J\x1b[2;3H"
                 b"\x1b[38;5;250mMeasuring the idle terminal. Animations start shortly.")
    try:
        time.sleep(args.warmup)
        gpu = []
        start = counters(args.emulator_pid, args.windowserver_pid)
        before = time.monotonic()
        while time.monotonic() - before < args.seconds:
            device = gpu_sample(args.gpu)
            if device is not None:
                gpu.append(device)
            time.sleep(min(4, max(0, args.seconds - (time.monotonic() - before))))
        result = differences(start, counters(args.emulator_pid, args.windowserver_pid),
                             time.monotonic() - before)
        result.update(columns=size[0], rows=size[1])
        if gpu:
            result["gpu_samples_pct"] = gpu
        return result
    finally:
        write_stdout(b"\x1b[0m\x1b[?25h\x1b[?1049l")


def grid(text):
    match = re.fullmatch(r"(\d+)x(\d+)", text.lower())
    if not match or any(not 4 <= int(value) <= 512 for value in match.groups()):
        raise argparse.ArgumentTypeError("use WIDTHxHEIGHT, with dimensions from 4 to 512")
    return tuple(map(int, match.groups()))


def optional_pid(text):
    if not text.strip():
        return None
    try:
        pid = int(text)
    except ValueError as error:
        raise argparse.ArgumentTypeError("use a single numeric process ID") from error
    if pid <= 0:
        raise argparse.ArgumentTypeError("use a positive process ID")
    return pid


def benchmark_config(audio):
    return """cycle = false
variant_cycle = false
intensity = 80
theme = "mocha-dark"
spectrum = "ribbon"
spectrum_color = "frequency"
clock = true
clock_style = "large"
clock_format = "hour12"
clock_seconds = true
show_fps = true
""" + ("audio_setup = true\n" if audio else "") + "[identity]\ndate = true\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/null"))
    parser.add_argument("--style", help="lock Spectrum to the specified style (use legacy aliases for paired runs)")
    parser.add_argument("--before", type=Path, help="also run the same matrix using a baseline build")
    parser.add_argument("--seconds", type=float, default=15)
    parser.add_argument("--warmup", type=float, default=5)
    parser.add_argument("--scene", choices=(*SCENES, "cacafire", "cmatrix"), action="append")
    parser.add_argument("--fps", choices=(15, 30, 60), type=int, action="append")
    parser.add_argument("--grid", action="append", type=grid)
    parser.add_argument("--visible", action="store_true")
    parser.add_argument("--emulator-pid", type=optional_pid, help="override terminal process detection")
    parser.add_argument("--pointer-sweep", action="store_true", help="replay a repeatable mouse path through the scene")
    parser.add_argument("--gpu", action="store_true", help="sample readable macOS GPU counters")
    parser.add_argument("--indexed", action="store_true", help="compare with 256-color escape sequences")
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument("--audio", action="store_true")
    sources.add_argument("--fixture-bands", action="store_true", help="use the same procedural frequency bands for each run")
    parser.add_argument("--theme", help="use the same palette for each NULL run")
    parser.add_argument("--wide", action="store_true", help="include a 180×54 headless grid")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    args.windowserver_pid = pid_of("WindowServer") if args.visible else None
    if args.visible and args.emulator_pid is None:
        args.emulator_pid = visible_emulator()
        if args.emulator_pid is None:
            print("Terminal PID unavailable. Measuring PTY traffic and NULL without emulator CPU.", file=sys.stderr)
    if args.seconds < 3 or args.warmup < 0:
        parser.error("measure for at least 3 seconds with a nonnegative warm-up")
    if args.visible and not (sys.stdin.isatty() and sys.stdout.isatty()):
        parser.error("--visible needs an interactive terminal")
    outer = os.get_terminal_size() if args.visible else None
    grids = args.grid or ([outer] if outer else [(120, 36), (180, 54)] if args.wide else [(120, 36)])
    if outer and any(w > outer.columns or h > outer.lines for w, h in grids):
        parser.error(f"outer window must be at least as large as the requested grid; got {outer}")
    scenes = args.scene or ["identity", "rain", "inferno"]
    rates = args.fps or [15, 30, 60]

    args.audio |= args.fixture_bands
    with tempfile.TemporaryDirectory(prefix="null-benchmark-") as folder:
        work = Path(folder)
        (work / "config.toml").write_text(benchmark_config(args.audio))
        baseline = idle(args, grids[0]) if args.visible else {}
        rows = []
        for label, binary in [("before", args.before), ("current", args.binary)]:
            if binary is None:
                continue
            for size in grids:
                for scene in scenes:
                    for fps in rates:
                        path = Path(shutil.which(scene)) if scene not in SCENES else binary
                        row = sample(path.resolve(), work, scene, fps, size, args.audio, args)
                        row["build"] = label
                        for name in ("emulator", "windowserver"):
                            key = name + "_cpu"
                            if key in row and key in baseline:
                                row[name + "_increment_pp"] = round(row[key] - baseline[key], 3)
                        rows.append(row)
                        if "completed_fps" in row:
                            cadence = f"{row['fps']:5.1f} generated/s, {row['completed_fps']:5.1f} completed/s"
                        else:
                            cadence = f"{row['fps']:5.1f} generated/s" if "fps" in row else "cadence unavailable"
                        cpu = f"{row['app_cpu']:5.2f}% CPU" if "app_cpu" in row else "CPU unavailable"
                        print(f"{label:7} {scene:10} {size[0]}×{size[1]} {fps:2} "
                              f"{cadence}, {row['pty_kib_s']:7.2f} KiB/s, app {cpu}", flush=True)
                        if args.out:
                            args.out.write_text(json.dumps(
                                {"cava_path": shutil.which("cava"), "idle": baseline, "cases": rows},
                                indent=2,
                            ) + "\n")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(130)
