#!/usr/bin/env python3
"""Exercise NULL through a real Unix PTY. No Python packages are required."""

import argparse
import fcntl
import os
from pathlib import Path
import pty
import select
import shlex
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
import tomllib


SCENES = (
    "identity", "rain", "inferno", "dimension", "spectrum",
    "orbit", "galaxy", "singularity", "records", "worlds",
)
ENTER = b"\x1b[?1049h"
LEAVE = b"\x1b[?1049l"


class Session:
    def __init__(self, binary, args, env, width=112, height=32):
        self.master, self.slave = pty.openpty()
        self.size(width, height)
        self.saved_attributes = termios.tcgetattr(self.slave)
        self.saved_flags = fcntl.fcntl(self.slave, fcntl.F_GETFL)
        self.process = subprocess.Popen(
            [str(binary), *args],
            stdin=self.slave, stdout=self.slave, stderr=self.slave, env=env,
            start_new_session=True,
        )

    def __enter__(self):
        return self

    def __exit__(self, *_):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()
        os.close(self.master)
        os.close(self.slave)

    def size(self, width, height):
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack("HHHH", height, width, 0, 0))

    def send(self, data):
        os.write(self.master, data)

    def until(self, check, timeout=4.0):
        if isinstance(check, bytes):
            needle = check
            check = lambda out: needle in out
        chunks = bytearray()
        end = time.monotonic() + timeout
        while time.monotonic() < end:
            if select.select([self.master], [], [], 0.04)[0]:
                chunks.extend(os.read(self.master, 65536))
            if check(chunks):
                return chunks
        raise AssertionError(f"terminal expectation timed out. Last output: {bytes(chunks[-320:])!r}")

    def quit_with(self, key=b"q", signal_number=None):
        if signal_number is None:
            self.send(key)
        else:
            self.process.send_signal(signal_number)
        output = self.until(LEAVE)
        assert b"\x1b[?25h" in output
        assert self.process.wait(timeout=2) == 0
        assert termios.tcgetattr(self.slave) == self.saved_attributes
        assert fcntl.fcntl(self.slave, fcntl.F_GETFL) == self.saved_flags
        return output


def check_scenes(binary, env):
    for index, scene in enumerate(SCENES):
        with Session(binary, [scene, "--no-audio", "--ascii"], env) as app:
            opened = app.until(scene.title().encode())
            assert ENTER in opened and b"\x1b[?25l" in opened
            for width, height in [(10, 4), (168, 45)]:
                app.size(width, height)
                app.process.send_signal(signal.SIGWINCH)
                app.until(b"\x1b[2J")
            app.quit_with(b"\x03" if index == 0 else b"q", signal.SIGTERM if index == 1 else None)


def check_fullscreen_backpressure(binary, env):
    # Deliberately stop reading the PTY, as a busy fullscreen terminal can do.
    # Input goes in the other direction and must remain usable.
    with Session(binary, ["inferno", "--no-audio"], env, 208, 70) as app:
        app.until(ENTER)
        time.sleep(0.45)
        for width, height in [(219, 72), (295, 90), (410, 132)]:
            app.size(width, height)
            app.process.send_signal(signal.SIGWINCH)
            time.sleep(0.012)
        time.sleep(0.22)
        app.send(b"q")
        assert app.process.wait(timeout=1.35) == 0
        assert termios.tcgetattr(app.slave) == app.saved_attributes
        app.until(LEAVE)

    with Session(binary, ["rain", "--no-audio"], env, 120, 35) as app:
        app.until(b"Rain")
        for width, height in [(210, 65), (320, 105), (410, 132)]:
            app.size(width, height)
            app.process.send_signal(signal.SIGWINCH)
            time.sleep(0.015)
        app.until(b"\x1b[2J")
        app.send(b"s")
        app.until(b"NULL / SETTINGS")
        app.quit_with()


def check_variants(binary, env, path):
    path.write_text("variant_cycle = false\nspectrum = 'mirror'\n")
    with Session(binary, ["spectrum", "--no-audio"], env) as app:
        app.until(ENTER)
        app.send(b"V")
        app.until(b"Terrain")
        app.send(b"v")
        app.until(b"Mirror")
        app.quit_with()
    with Session(binary, ["dimension", "--no-audio", "--object", "cube"], env) as app:
        app.until(ENTER)
        app.send(b"V")
        app.until(b"Sphere")
        app.quit_with()


def check_settings(binary, env, path):
    with Session(binary, ["rain", "--settings", "--theme", "purple", "--no-audio"], env) as app:
        app.until(b"NULL / SETTINGS")
        app.send(b"\x1b[B\x1b[B\r" + b"\x7f" * 4 + b"STATION-7\r\t")
        app.send(b"\x13")
        app.until(b"Settings saved")
        app.quit_with()
    config = tomllib.loads(path.read_text())
    assert config["scene"] == "spectrum" and config["theme"] == "mocha-dark" and config["audio"]
    assert config["identity"]["text"] == "STATION-7"

    with Session(binary, ["--settings", "--no-audio"], env) as app:
        app.until(b"NULL / SETTINGS")
        app.send(b"\x1b[F\r\x1b")
        app.until(b"Settings cancelled")
        app.quit_with()
    assert tomllib.loads(path.read_text()) == config

    with Session(binary, ["--settings", "--no-audio"], env) as app:
        app.until(b"NULL / SETTINGS")
        app.send(b"\x12\r")
        app.until(b"Y confirm")
        app.send(b"y")
        app.until(b"Defaults loaded")
        app.send(b"\x1b")
        app.until(b"Settings cancelled")
        app.quit_with()
    assert tomllib.loads(path.read_text()) == config

    with Session(binary, ["--settings", "--no-audio"], env) as app:
        app.until(b"NULL / SETTINGS")
        app.send(b"\x12y\x13")
        app.until(b"Settings saved")
        app.quit_with()
    restored = tomllib.loads(path.read_text())
    assert restored["cycle"] and restored["cycle_seconds"] == 45
    assert restored["identity"] == dict(text="NULL", subtitle="", secondary="", date=True, visible=True, layout="auto")
    assert restored["variant_cycle"] and restored["variant_seconds"] == 20 and restored["showcase"]
    assert restored["spectrum"] == "ribbon" and restored["spectrum_color"] == "frequency"
    assert restored["clock"] and restored["clock_style"] == "large" and restored["clock_format"] == "hour12"
    assert restored["clock_seconds"] and restored["show_fps"] and restored["intensity"] == 80

    invalid = b"broken = [\xff"
    path.write_bytes(invalid)
    with Session(binary, ["--settings", "--no-audio"], env) as app:
        app.until(b"NULL / SETTINGS")
        app.send(b"\x13")
        app.until(b"Settings saved")
        app.quit_with()
    assert tomllib.loads(path.read_text())["identity"]["text"] == "NULL"
    assert [p.read_bytes() for p in path.parent.glob("config.invalid-*.toml")] == [invalid]


def check_audio(binary, env, work, config):
    driver = work / "cava-fixture.py"
    driver.write_text("""import os, pathlib, sys, time
cfg = pathlib.Path(sys.argv[2])
ini = cfg.read_text()
assert "raw_target = /dev/stdout" in ini
assert "source = tap" in ini or "source = auto" in ini
assert pathlib.Path(os.environ["XDG_CONFIG_HOME"]) == cfg.parent
with open(os.environ["NULL_TEST_CHILDREN"], "a") as children:
    print(f"{os.getpid()}\t{cfg.parent}", file=children)
at = time.monotonic()
while True:
    # NULL waits about two seconds before it calls a pause silence, and a busy
    # machine stretches every sleep, so the pause is far longer than that.
    gain = "430;" if (time.monotonic() - at) % 8 < 1.55 else "0;"
    print(gain * 64, flush=True)
    time.sleep(1 / 30)
""")
    cava = work / "cava"
    cava.write_text(
        "#!/bin/sh\n"
        "if [ \"$1\" = -v ]; then printf 'cava 1.0.0\\n'; exit; fi\n"
        f"exec {shlex.quote(sys.executable)} {shlex.quote(str(driver))} \"$@\"\n"
    )
    cava.chmod(0o700)
    config.write_text("hud = true\n")
    children = work / "child-processes"
    fixture_env = dict(env, PATH=f"{work}{os.pathsep}{env['PATH']}", NULL_TEST_CHILDREN=str(children))

    def recorded():
        return [line.split("\t", 1) for line in children.read_text().splitlines()] if children.exists() else []

    def reaped(row):
        pid, folder = row
        try:
            os.kill(int(pid), 0)
        except ProcessLookupError:
            return not Path(folder).exists()
        return False

    doctor = subprocess.check_output([binary, "doctor"], env=fixture_env, text=True)
    assert "1.0.0" in doctor, doctor
    if sys.platform == "darwin":
        with Session(binary, ["spectrum"], fixture_env) as app:
            # The first letter can already be on screen from "STARTING".
            app.until(b"ETUP")
            assert not recorded()
            app.quit_with()
    with Session(binary, ["spectrum", "--audio-setup"], fixture_env) as app:
        # Differential rendering can preserve the existing "AUDIO " prefix.
        app.until(b"LIVE", timeout=12)
        app.until(b"LISTENING", timeout=12)
        app.send(b"a")
        app.until(lambda _: len(recorded()) == 1 and reaped(recorded()[0]))
        app.send(b"a")
        app.until(lambda _: len(recorded()) == 2)
        app.quit_with()
        assert reaped(recorded()[1])

    with Session(binary, ["spectrum", "--no-audio"], fixture_env) as app:
        app.until(ENTER)
        app.send(b"m")
        app.until(b"IMULATED")
        assert len(recorded()) == 2
        app.send(b"m")
        app.until(b"MBIENT")
        app.quit_with()

    with Session(binary, ["spectrum", "--audio-setup"], fixture_env) as app:
        app.until(ENTER)
        app.send(b"m")
        app.until(b"IMULATED")
        app.until(b"LIVE", timeout=12)
        app.until(b"IMULATED", timeout=12)
        app.send(b"a")
        app.until(lambda _: len(recorded()) == 3 and reaped(recorded()[-1]))
        app.send(b"m")
        app.until(b"MBIENT")
        app.quit_with()
        assert reaped(recorded()[-1])


def check_shutdown(binary, env, work, config):
    # A CAVA wrapper leaves a process holding both pipes after its own exit.
    config.write_text("hud = true\n")
    cava = work / "cava"
    marker = work / "pipe-holder.pid"
    wrapper = work / "hold-pipe.py"
    wrapper.write_text(
        "import os, pathlib, subprocess, time\n"
        "holder = subprocess.Popen(['/bin/sleep', '12'])\n"
        "pathlib.Path(os.environ['NULL_TEST_HOLDER']).write_text(str(holder.pid))\n"
        "time.sleep(30)\n"
    )
    cava.write_text(
        "#!/bin/sh\n"
        "if [ \"$1\" = -v ]; then printf 'cava 1.0.0\\n'; exit; fi\n"
        f"exec {shlex.quote(sys.executable)} {shlex.quote(str(wrapper))}\n"
    )
    cava.chmod(0o700)
    fixture = dict(env, PATH=f"{work}{os.pathsep}{env['PATH']}", NULL_TEST_HOLDER=str(marker))
    for mode in ("q", "interrupt", "terminate", "hangup"):
        marker.unlink(missing_ok=True)
        with Session(binary, ["inferno", "--audio-setup"], fixture) as app:
            app.until(lambda _: marker.exists() and bool(marker.read_text()))
            holder = int(marker.read_text())
            try:
                if mode == "hangup":
                    app.process.send_signal(signal.SIGHUP)
                    assert app.process.wait(timeout=1.25) == 0
                    assert termios.tcgetattr(app.slave) == app.saved_attributes
                else:
                    app.send(b"\x1b[<35;51;25M")
                    app.quit_with(b"\x03" if mode == "interrupt" else b"q",
                                  signal.SIGTERM if mode == "terminate" else None)
            finally:
                try:
                    os.kill(holder, signal.SIGTERM)
                except ProcessLookupError:
                    pass


    # A blocked version probe must also be cancellable, before capture starts.
    marker.unlink(missing_ok=True)
    cava.write_text(
        "#!/bin/sh\n"
        'printf "%s\\n" "$$" > "$NULL_TEST_HOLDER"\n'
        "exec /bin/sleep 30\n"
    )
    with Session(binary, ["inferno", "--audio-setup"], fixture) as app:
        app.until(lambda _: marker.exists() and bool(marker.read_text()))
        probe = int(marker.read_text())
        app.quit_with()
        try:
            os.kill(probe, 0)
        except ProcessLookupError:
            pass
        else:
            os.kill(probe, signal.SIGTERM)
            raise AssertionError("CAVA version probe survived NULL")


def check_interactive_shell(binary, env):
    command = (
        '"$NULL_TEST_BINARY" rain --no-audio; status=$?; '
        "printf '\\nNULL returned %s\\n' \"$status\"; "
        "read -r line; printf 'Shell received %s\\n' \"$line\""
    )
    for key in (b"q", b"\x03"):
        with Session(Path("/bin/sh"), ["-i", "-c", command],
                     dict(env, NULL_TEST_BINARY=str(binary))) as shell:
            shell.until(ENTER)
            shell.send(key)
            output = shell.until(b"NULL returned 0")
            assert LEAVE in output and b"\x1b[?25h" in output
            assert termios.tcgetattr(shell.slave) == shell.saved_attributes
            shell.send(b"ready\n")
            shell.until(b"Shell received ready")
            assert shell.process.wait(timeout=1) == 0


def check_terminal_close(binary, env):
    pid, master = pty.fork()
    if pid == 0:
        os.execve(binary, [str(binary), "inferno", "--no-audio"], env)
    try:
        fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 49, 211, 0, 0))
        ready = bytearray()
        deadline = time.monotonic() + 2
        while ENTER not in ready and time.monotonic() < deadline:
            if select.select([master], [], [], 0.05)[0]:
                ready.extend(os.read(master, 65536))
        assert ENTER in ready
    finally:
        os.close(master)
    deadline = time.monotonic() + 2
    while time.monotonic() < deadline:
        child, status = os.waitpid(pid, os.WNOHANG)
        if child:
            assert os.WIFEXITED(status) or os.WTERMSIG(status) == signal.SIGHUP
            return
        time.sleep(0.02)
    os.kill(pid, signal.SIGKILL)
    os.waitpid(pid, 0)
    raise AssertionError("NULL remained alive after its controlling terminal closed")


def check_weather(binary, env, work, config):
    calls = work / "curl-calls"
    curl = work / "curl"
    curl.write_text(
        "#!/bin/sh\n"
        'printf "%s\\n" "$*" >> "$NULL_TEST_WEATHER"\n'
        "printf '%s\\n' '{\"current\":{\"temperature_2m\":21,\"weather_code\":0}}'\n"
    )
    curl.chmod(0o700)
    fixture_env = dict(env, PATH=f"{work}{os.pathsep}{env['PATH']}", NULL_TEST_WEATHER=str(calls))
    for enabled in (False, True, True):
        config.write_text(f'weather = {str(enabled).lower()}\nweather_location = "27.7, 85.3"\n')
        with Session(binary, ["identity", "--ascii", "--no-audio"], fixture_env) as app:
            app.until(ENTER)
            if enabled:
                app.until(b"21C  Clear")
            else:
                time.sleep(0.25)
                assert not calls.exists()
            app.quit_with()
    assert len(calls.read_text().splitlines()) == 1
    cache = tomllib.loads(config.with_suffix(".weather.toml").read_text())
    assert cache["reading"]["temperature_2m"] == 21


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", default="target/release/null", type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    with tempfile.TemporaryDirectory(prefix="null-terminal-check-") as folder:
        work = Path(folder)
        config = work / "config.toml"
        config.write_text("hud = true\n")
        env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", NULL_CONFIG=str(config))
        env.pop("NO_COLOR", None)
        check_scenes(binary, env)
        check_fullscreen_backpressure(binary, env)
        check_variants(binary, env, config)
        check_settings(binary, env, config)
        check_audio(binary, env, work, config)
        check_shutdown(binary, env, work, config)
        check_interactive_shell(binary, env)
        check_terminal_close(binary, env)
        check_weather(binary, env, work, config)
        result = subprocess.run([binary, "--no-audio"], env=env, stdin=subprocess.DEVNULL, capture_output=True)
        assert result.returncode != 0 and not result.stdout and b"interactive terminal" in result.stderr
    print("Passed ten scenes, fullscreen backpressure, signals, settings save/cancel/reset, live/simulated audio, audio cleanup, shell return, weather consent and cache, and non-interactive launch.")


if __name__ == "__main__":
    main()
