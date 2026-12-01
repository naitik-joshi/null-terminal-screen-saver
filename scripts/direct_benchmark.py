#!/usr/bin/env python3
"""Measure a normal NULL launch attached directly to the current visible terminal."""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

from benchmark import (
    SCENES,
    benchmark_config,
    counters,
    differences,
    gpu_sample,
    idle,
    pid_of,
    visible_emulator,
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scene", action="append", choices=SCENES, required=True)
    parser.add_argument("--binary", type=Path, default=Path("target/release/null"))
    parser.add_argument("--before", type=Path)
    parser.add_argument("--audio", action="store_true")
    parser.add_argument("--style", help="hold this style in Spectrum samples")
    parser.add_argument("--gpu", action="store_true")
    parser.add_argument("--seconds", type=int, default=12)
    parser.add_argument("--warmup", type=int, default=4)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if not os.isatty(0) or not os.isatty(1) or args.seconds < 3 or args.warmup < 1:
        parser.error(
            "requires a visible terminal, a warm-up and at least three measured seconds"
        )
    args.emulator_pid = visible_emulator()
    args.windowserver_pid = pid_of("WindowServer")
    grid = os.get_terminal_size()
    baseline = idle(args, grid)
    rows = []
    with tempfile.TemporaryDirectory(prefix="null-direct-") as tmp:
        folder = Path(tmp)
        config = folder / "config.toml"
        config.write_text(benchmark_config(args.audio))
        report = folder / "frame.json"
        env = dict(
            os.environ,
            NULL_CONFIG=str(config),
            NULL_FRAME_REPORT=str(report),
            NULL_FRAME_WARMUP=str(args.warmup),
        )
        # A .command launched by an automation host can inherit NO_COLOR even
        # inside a true-colour Terminal.app window. Match the visible PTY harness.
        env.pop("NO_COLOR", None)
        diagnostic = subprocess.check_output(
            [args.binary.resolve(), "doctor"], env=env, text=True
        )
        capability = next(
            line for line in diagnostic.splitlines() if line.startswith("Terminal ")
        )

        for scene in args.scene:
            for name, binary in [("before", args.before), ("current", args.binary)]:
                if binary is None:
                    continue
                report.unlink(missing_ok=True)
                args_list = [binary.resolve(), scene, "--fps", "60"]
                if scene == "spectrum" and args.style:
                    args_list += ["--style", args.style]
                if not args.audio:
                    args_list.append("--no-audio")
                with subprocess.Popen(args_list, env=env) as app:
                    try:
                        time.sleep(args.warmup)
                        cava = pid_of("cava", app.pid) if args.audio else None
                        start = counters(
                            args.emulator_pid, args.windowserver_pid, app.pid, cava
                        )
                        since = time.monotonic()
                        samples = []
                        while time.monotonic() - since < args.seconds:
                            if app.poll() is not None:
                                raise SystemExit("direct run interrupted")
                            if os.get_terminal_size() != grid:
                                raise RuntimeError(
                                    "terminal resized during measurement"
                                )
                            gpu = gpu_sample(args.gpu)
                            if gpu is not None:
                                samples.append(gpu)
                            time.sleep(
                                min(
                                    2, max(0, args.seconds - (time.monotonic() - since))
                                )
                            )
                        duration = time.monotonic() - since
                        end = counters(
                            args.emulator_pid, args.windowserver_pid, app.pid, cava
                        )
                    finally:
                        if app.poll() is None:
                            app.send_signal(signal.SIGTERM)
                        app.wait(timeout=4)
                if app.returncode != 0 or not report.exists():
                    raise RuntimeError("NULL exited without a frame report")
                row = json.loads(report.read_text())
                interval = (row["frames"] - 1) / row["fps"]
                row.update(
                    scene=scene,
                    spectrum_style=args.style if scene == "spectrum" else None,
                    build=name,
                    grid=list(grid),
                    audio=args.audio,
                    measured_seconds=duration,
                    write_kib_s=row["bytes"] / 1024 / interval,
                    gpu_samples_pct=samples,
                    **differences(start, end, duration),
                )
                for process in ("emulator", "windowserver"):
                    key = process + "_cpu"
                    if key in row and key in baseline:
                        row[process + "_increment_pp"] = round(
                            row[key] - baseline[key], 3
                        )
                rows.append(row)
                args.out.write_text(
                    json.dumps(
                        dict(
                            transport="direct",
                            terminal=capability,
                            idle=baseline,
                            cases=rows,
                        ),
                        indent=2,
                    )
                    + "\n"
                )
                print(
                    f'{name} {scene}: {row["fps"]:.1f} generated/s, {row["completed_fps"]:.1f} completed/s',
                    flush=True,
                )


if __name__ == "__main__":
    main()
