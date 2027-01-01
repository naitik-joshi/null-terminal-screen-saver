#!/usr/bin/env python3
"""Measure what NULL really costs on macOS: joules, wakeups and terminal redraws.

Run it with no arguments for headless numbers (every scene at once, in private
PTYs). Use --visible from inside Terminal.app or Ghostty to include the terminal
itself, which is where nearly all of the energy goes. Counters come from
proc_pid_rusage, so nothing here needs sudo.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import ctypes
import json
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import time

from terminal_check import ENTER, Session

FIELDS = (
    "user_time system_time pkg_idle_wkups interrupt_wkups pageins wired_size resident_size "
    "phys_footprint proc_start proc_exit child_user child_system child_idle_wkups "
    "child_interrupt_wkups child_pageins child_elapsed disk_read disk_written qos_default "
    "qos_maintenance qos_background qos_utility qos_legacy qos_user_initiated "
    "qos_user_interactive billed_system serviced_system logical_writes lifetime_footprint "
    "instructions cycles billed_energy serviced_energy interval_footprint runnable_time flags "
    "user_ptime system_ptime pinstructions pcycles energy_nj penergy_nj"
).split()


class Usage(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(name, ctypes.c_uint64) for name in FIELDS] + [
        ("reserved", ctypes.c_uint64 * 24)
    ]


class Timebase(ctypes.Structure):
    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


LIBC = ctypes.CDLL(None, use_errno=True)
TICK = Timebase()
LIBC.mach_timebase_info(ctypes.byref(TICK))


def usage(pid):
    """Totals for one process since it started, or None when it is not ours to read."""
    info = Usage()
    if pid is None or LIBC.proc_pid_rusage(pid, 6, ctypes.byref(info)) != 0:
        return None
    return {
        "cpu_s": (info.user_time + info.system_time) * TICK.numer / TICK.denom / 1e9,
        "joules": info.energy_nj / 1e9,
        "wakeups": info.pkg_idle_wkups + info.interrupt_wkups,
        "instructions": info.instructions,
        "rss_mib": info.resident_size / 2**20,
    }


def spent(before, after, seconds):
    if not before or not after:
        return {}
    return {
        "cpu_pct": round((after["cpu_s"] - before["cpu_s"]) * 100 / seconds, 3),
        "mw": round((after["joules"] - before["joules"]) * 1000 / seconds, 2),
        "wakeups_s": round((after["wakeups"] - before["wakeups"]) / seconds, 1),
        "minstr_s": round((after["instructions"] - before["instructions"]) / seconds / 1e6, 2),
        "rss_mib": round(after["rss_mib"], 1),
    }


def profile(folder, hud):
    config = folder / "config.toml"
    config.write_text(
        "cycle = false\nvariant_cycle = false\nclock = true\nclock_seconds = true\n"
        f"hud = false\nshow_fps = {str(hud).lower()}\n"
    )
    return config


def flags(case, args):
    words = case.split()
    if args.fps:
        words += ["--fps", args.fps]
    return words + ["--no-audio"]


def headless(binary, case, args):
    width, height = args.grid
    with tempfile.TemporaryDirectory(prefix="null-energy-") as tmp:
        folder = Path(tmp)
        report = folder / "report.json"
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor",
                   NULL_CONFIG=str(profile(folder, args.hud)), NULL_FRAME_REPORT=str(report),
                   NULL_FRAME_WARMUP=str(args.warmup))
        env.pop("NO_COLOR", None)
        with Session(binary, flags(case, args), env, width, height) as app:
            app.until(ENTER)
            if args.music:
                app.send(b"m")
            start = time.monotonic()
            before = None
            while (now := time.monotonic()) < start + args.warmup + args.seconds:
                if before is None and now >= start + args.warmup:
                    before, origin = usage(app.process.pid), now
                if select.select([app.master], [], [], 0.05)[0]:
                    os.read(app.master, 65536)
            row = spent(before, usage(app.process.pid), time.monotonic() - origin)
            app.quit_with()
        return row | traffic(report, args)


def traffic(report, args):
    data = json.loads(report.read_text()) if report.exists() else {}
    if not data.get("fps"):
        return {}
    seconds = max(data["frames"] - 1, 1) / data["fps"]
    return {"frames_s": round(data["fps"], 1), "draws_s": round(data["writes"] / seconds, 1),
            "kib_s": round(data["bytes"] / seconds / 1024, 1)}


def emulator():
    pid = os.getppid()
    for _ in range(12):
        row = subprocess.run(["/bin/ps", "-p", str(pid), "-o", "ppid=,comm="],
                             capture_output=True, text=True).stdout.strip().split(None, 1)
        if len(row) != 2:
            break
        if Path(row[1]).name.casefold() in {"terminal", "ghostty", "iterm2", "kitty", "wezterm-gui"}:
            return pid
        if int(row[0]) <= 1:
            break
        pid = int(row[0])
    return None


def resting(terminal, seconds=1.0):
    """What the terminal spends on everything else, such as its other windows."""
    sys.stdout.write("\x1b[?1049h\x1b[?25l\x1b[2J")
    sys.stdout.flush()
    time.sleep(0.3)
    before, origin = usage(terminal), time.monotonic()
    time.sleep(seconds)
    idle = spent(before, usage(terminal), time.monotonic() - origin)
    sys.stdout.write("\x1b[?25h\x1b[?1049l")
    sys.stdout.flush()
    return idle


def visible(binaries, args):
    terminal = emulator()
    if terminal is None or not sys.stdout.isatty():
        raise SystemExit("run --visible inside Terminal.app, Ghostty, iTerm2, kitty or WezTerm")
    width, height = args.grid
    sys.stdout.write(f"\x1b[8;{height};{width}t")
    sys.stdout.flush()
    time.sleep(0.8)
    rows = []
    idle = resting(terminal)
    with tempfile.TemporaryDirectory(prefix="null-energy-") as tmp:
        folder = Path(tmp)
        report = folder / "report.json"
        env = dict(os.environ, NULL_CONFIG=str(profile(folder, args.hud)),
                   NULL_FRAME_REPORT=str(report), NULL_FRAME_WARMUP=str(args.warmup))
        env.pop("NO_COLOR", None)
        for case in args.case:
            for name, binary in binaries:
                report.unlink(missing_ok=True)
                with subprocess.Popen([binary, *flags(case, args)], env=env) as app:
                    time.sleep(args.warmup)
                    first = usage(terminal), usage(app.pid)
                    origin = time.monotonic()
                    time.sleep(args.seconds)
                    seconds = time.monotonic() - origin
                    last = usage(terminal), usage(app.pid)
                    app.terminate()
                    app.wait(timeout=4)
                cost = spent(first[0], last[0], seconds)
                # Other windows change what they do, so idle is taken on both sides.
                after = resting(terminal)
                rest = {key: (idle[key] + after[key]) / 2 for key in ("mw", "minstr_s")}
                drift = round(after["minstr_s"] - idle["minstr_s"])
                idle = after
                rows.append(dict(
                    case=case, build=name, grid=list(os.get_terminal_size()),
                    app=spent(first[1], last[1], seconds), terminal=cost,
                    total_mw=round(spent(first[1], last[1], seconds)["mw"] + cost["mw"] - rest["mw"], 1),
                    terminal_work=round(cost["minstr_s"] - rest["minstr_s"]), idle_drift=drift,
                    **traffic(report, args),
                ))
                save(args, {"terminal": os.environ.get("TERM_PROGRAM"), "idle": idle, "cases": rows})


def save(args, payload):
    if args.out:
        args.out.write_text(json.dumps(payload, indent=1) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", nargs="*", help='scene and flags, for example "spectrum --style halo"')
    parser.add_argument("--binary", type=Path, default=Path("target/release/null"))
    parser.add_argument("--before", type=Path, help="measure a second build for comparison")
    parser.add_argument("--visible", action="store_true", help="include the terminal this runs in")
    parser.add_argument("--music", action="store_true", help="press M for the simulated rhythm (headless)")
    parser.add_argument("--hud", action="store_true")
    parser.add_argument("--fps", choices=("15", "30", "60"))
    parser.add_argument("--seconds", type=float, default=8)
    parser.add_argument("--warmup", type=float, default=2)
    parser.add_argument("--grid", default="150x40", type=lambda v: tuple(map(int, v.split("x"))))
    parser.add_argument("--jobs", type=int, default=5, help="headless samples to run side by side")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    if sys.platform != "darwin":
        raise SystemExit("energy counters are only available on macOS")
    args.case = args.case or ["identity", "rain", "inferno", "dimension", "spectrum", "orbit",
                              "galaxy", "singularity"]
    binaries = [("before", args.before.resolve())] if args.before else []
    binaries.append(("current", args.binary.resolve()))
    if args.visible:
        visible(binaries, args)
        return
    plan = [(name, binary, case) for case in args.case for name, binary in binaries]
    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(lambda job: headless(job[1], job[2], args), plan))
    rows = [dict(build=name, case=case, **row) for (name, _, case), row in zip(plan, rows)]
    for row in rows:
        print(f"{row['build']:8} {row['case']:30} {row.get('draws_s', 0):5.1f} draws/s "
              f"{row.get('kib_s', 0):7.1f} KiB/s {row.get('cpu_pct', 0):5.2f}% CPU "
              f"{row.get('mw', 0):6.1f} mW {row.get('wakeups_s', 0):6.1f} wakeups/s")
    save(args, {"grid": list(args.grid), "music": args.music, "cases": rows})


if __name__ == "__main__":
    main()
