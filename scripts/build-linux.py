#!/usr/bin/env python3
"""Builds futschi for Linux and packs it.

The result is target/dist/futschi-linux-x86_64.tar.gz,
or with another --profile, such as release-z, futschi-linux-x86_64-z.tar.gz.
"""

import argparse
import shutil
import subprocess
import tarfile
from pathlib import Path

TARGET = "x86_64-unknown-linux-gnu"

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "target" / "dist"


def profile():
    """The Cargo profile to build with, and what it adds to the names of the results."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--profile", default="release", choices=["release", "release-2", "release-z"])
    name = parser.parse_args().profile
    return name, name.removeprefix("release")


def pack(profile, suffix):
    name = f"futschi-linux-x86_64{suffix}"
    out = DIST / name
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    program = Path(shutil.copy2(ROOT / "target" / TARGET / profile / "futschi", out))
    # It loads libgphoto2 by itself, to say so when it is missing; see src/camera/gp.rs.
    if "libgphoto2" in subprocess.run(["readelf", "-d", program], check=True, capture_output=True, text=True).stdout:
        raise SystemExit("futschi is linked with libgphoto2, so it won't start without it")
    # For the launcher and the dock; README.md says where they go.
    shutil.copy2(ROOT / "assets/futschi.desktop", out)
    shutil.copy2(ROOT / "assets/futschi.png", out)
    shutil.copy2(ROOT / "README.md", out)
    shutil.copy2(ROOT / "LICENSE", out)
    archive = DIST / f"{name}.tar.gz"
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(out, name)
    print(archive, f"{archive.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    name, suffix = profile()
    subprocess.run(["cargo", "build", "--profile", name, "--locked", "--target", TARGET], cwd=ROOT, check=True)
    pack(name, suffix)
