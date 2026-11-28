#!/usr/bin/env python3
"""Package the native release binary and record its SHA-256 checksum."""

import hashlib
import os
from pathlib import Path
import sys
import tarfile
import tomllib
import zipfile


def main():
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    if os.environ["RELEASE_VERSION"] != f"v{version}":
        raise SystemExit(f"Release version must match Cargo.toml (v{version})")
    target = os.environ["RELEASE_TARGET"]
    name = f"null-v{version}-{target}"
    windows = sys.platform == "win32"
    binary = Path("target/release") / ("null.exe" if windows else "null")
    docs = [Path("README.md"), Path("LICENSE"), Path("docs/audio.md"), Path("docs/performance.md"),
            *sorted(Path("docs/images").glob("*.png"))]
    files = [(binary, binary.name), *((path, path.as_posix()) for path in docs)]
    out = Path("dist")
    out.mkdir(exist_ok=True)
    if windows:
        archive = out / f"{name}.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
            for path, relative in files:
                bundle.write(path, f"{name}/{relative}")
    else:
        archive = out / f"{name}.tar.gz"
        with tarfile.open(archive, "w:gz") as bundle:
            for path, relative in files:
                bundle.add(path, f"{name}/{relative}")
    with archive.open("rb") as file:
        checksum = hashlib.file_digest(file, "sha256").hexdigest()
    archive.with_suffix(archive.suffix + ".sha256").write_text(f"{checksum}  {archive.name}\n")


if __name__ == "__main__":
    main()
