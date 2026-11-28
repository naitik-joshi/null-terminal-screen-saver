#!/usr/bin/env python3
"""Measure a release build in a PTY, with optional output to a real terminal emulator."""

import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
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


def process_stats(pid):
    if not pid:
        return None
    try:
        raw = subprocess.check_output(
            ["ps", "-p", str(pid), "-o", "time=,rss="], text=True, stderr=subprocess.DEVNULL
        ).split()
        cpu = 0.0
        for part in raw[0].replace("-", ":").split(":"):
            cpu = cpu * 60 + float(part)
        return cpu, int(raw[1]) / 1024
    except (subprocess.CalledProcessError, IndexError):
        return None


def measured(source, start, end, wall):
    if start is None or end is None:
        return {}
    return {source + "_cpu": (end[0] - start[0]) * 100 / wall, source + "_rss_mib": end[1]}


def child_cava(pid):
    match = subprocess.run(
        ["pgrep", "-P", str(pid), "-x", "cava"], capture_output=True, text=True
    )
    return int(match.stdout.split()[0]) if match.returncode == 0 else None


def write_stdout(data):
    while data:
        data = data[os.write(sys.stdout.fileno(), data):]


@contextmanager
def forward_input(visible):
    if not visible:
        yield None
        return
    fd = sys.stdin.fileno()
    original = termios.tcgetattr(fd)
    tty.setraw(fd)
    try:
        yield fd
    finally:
        termios.tcsetattr(fd, termios.TCSANOW, original)


def sample(binary, workspace, scene, fps, size, audio, args):
    width, height = size
    report_path = workspace / "frames.json"
    report_path.unlink(missing_ok=True)
    env = dict(os.environ, NULL_CONFIG=str(workspace / "config.toml"), NULL_FRAME_REPORT=str(report_path))
    if not args.visible:
        env.update(TERM="xterm-256color", COLORTERM="truecolor")
        env.pop("NO_COLOR", None)
    flags = [scene, "--fps", str(fps)]
    if not audio:
        flags.append("--no-audio")
    emulator = args.emulator_pid if args.visible else None
    em_start = process_stats(emulator)
    from_time = time.monotonic()
    with Session(binary, flags, env, width, height) as app, forward_input(args.visible) as input_fd:
        read_fds = [app.master] if input_fd is None else [app.master, input_fd]
        current_size = size
        resizes = 0
        resized_at = 0.0
        interrupted = False
        cava = None
        cava_start = None
        cava_at = 0
        quit_at = None
        remaining = b""
        while True:
            now = time.monotonic()
            elapsed = now - from_time
            if audio and cava_start is None and 1.0 <= elapsed < args.seconds - 1 and now >= cava_at:
                cava_at = now + 0.5
                cava = child_cava(app.process.pid)
                cava_start = process_stats(cava)
                if cava_start is not None:
                    cava_started = now
            if args.visible and now >= resized_at:
                resized_at = now + 0.2
                updated_size = os.get_terminal_size()
                if updated_size != current_size:
                    current_size = updated_size
                    resizes += 1
                    app.size(*updated_size)
                    app.process.send_signal(signal.SIGWINCH)
            if (elapsed >= args.seconds or interrupted) and quit_at is None:
                quit_at = now
                cava_end = process_stats(cava)
                em_end = process_stats(emulator)
                app.send(b"q")
            readable = select.select(read_fds, [], [], 0.035)[0]
            if input_fd is not None and input_fd in readable:
                keys = os.read(input_fd, 4096)
                interrupted |= b"\x03" in keys or keys.lower() == b"q"
                if keys and not interrupted:
                    app.send(keys)
            if app.master in readable:
                data = os.read(app.master, 65536)
                if args.visible:
                    write_stdout(data)
                if LEAVE in remaining + data:
                    break
                remaining = data[-len(LEAVE):]
            if elapsed > args.seconds + 4:
                raise RuntimeError(f"{scene} at {width}x{height} failed to finish")
        _, status, usage = os.wait4(app.process.pid, 0)
        app.process.returncode = os.waitstatus_to_exitcode(status)
        if app.process.returncode != 0:
            raise RuntimeError(f"NULL exited with status {app.process.returncode}")
    wall = time.monotonic() - from_time
    if interrupted:
        raise KeyboardInterrupt
    result = json.loads(report_path.read_text())
    result.update(
        scene=scene, requested_fps=fps, columns=width, rows=height, audio=audio,
        wall_seconds=wall, resizes=resizes, final_columns=current_size[0], final_rows=current_size[1],
        app_cpu=(usage.ru_utime + usage.ru_stime) * 100 / wall,
        app_rss_mib=usage.ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024),
    )
    result.update(measured("emulator", em_start, em_end, quit_at - from_time))
    if cava_start and cava_end:
        result.update(measured("cava", cava_start, cava_end, quit_at - cava_started))
        result["combined_cpu"] = result["app_cpu"] + result["cava_cpu"]
        result["combined_rss_mib"] = result["app_rss_mib"] + result["cava_rss_mib"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/null"))
    parser.add_argument("--seconds", type=float, default=8.0)
    parser.add_argument("--scene", action="append", help="include only the given scenes")
    parser.add_argument("--visible", action="store_true")
    parser.add_argument("--emulator-pid", type=int)
    parser.add_argument("--wide", action="store_true", help="also measure dense and sparse scenes at larger sizes")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if args.seconds < 3:
        parser.error("--seconds must be at least 3")
    if args.visible and not (sys.stdin.isatty() and sys.stdout.isatty()):
        parser.error("--visible needs an interactive terminal")
    binary = args.binary.resolve()

    with tempfile.TemporaryDirectory(prefix="null-benchmark-") as folder:
        work = Path(folder)
        (work / "config.toml").write_text("")
        idle = {}
        if args.visible:
            size = os.get_terminal_size()
            # Let the window, PTY, and font/graphics caches warm up before measuring.
            sample(binary, work, "rain", 60, size, False, args)
            idle_started = time.monotonic()
            em_start = process_stats(args.emulator_pid)
            time.sleep(4)
            idle = measured("emulator", em_start, process_stats(args.emulator_pid), time.monotonic() - idle_started)
            cases = [("rain", fps, size, False) for fps in (15, 30, 60)]
            if args.wide:
                cases += [(scene, 60, size, False) for scene in ("identity", "inferno")]
        else:
            cases = [
                ("rain", fps, size, False) for size in ((80, 24), (120, 36), (180, 54))
                for fps in (15, 30, 60)
            ]
            cases.extend((scene, 60, (120, 36), False) for scene in
                         ("identity", "spectrum", "dimension", "inferno", "hyperspace"))
            cases.extend(("spectrum", 60, size, True) for size in ((120, 36), (180, 54)))
            if args.wide:
                cases += [(scene, 60, (240, 80), False) for scene in ("identity", "rain", "inferno")]
        if args.scene:
            cases = [case for case in cases if case[0] in args.scene]
            if not cases:
                parser.error("none of the requested scenes are in the benchmark matrix")
        results = []
        for scene, fps, size, audio in cases:
            row = sample(binary, work, scene, fps, size, audio, args)
            results.append(row)
            print(
                f"{scene:10} {size[0]:3}x{size[1]:3} {fps:2} → {row['fps']:5.1f} FPS  "
                f"p95 {row['p95_ms']:5.1f} ms  CPU {row['app_cpu']:5.2f}%  "
                f"RSS {row['app_rss_mib']:5.2f} MiB"
                + (f"  emulator CPU {row['emulator_cpu']:5.2f}%" if "emulator_cpu" in row else ""),
                flush=True,
            )
        if args.out:
            args.out.write_text(json.dumps(
                {"cava_path": shutil.which("cava"), "emulator_idle": idle, "cases": results},
                indent=2,
            ) + "\n")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(130)
