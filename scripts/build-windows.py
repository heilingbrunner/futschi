#!/usr/bin/env python3
"""Builds futschi for Windows on Linux and packs it with everything it needs.

Needs clang, lld and llvm. libgphoto2 comes ready-made from MSYS2
(its CLANG64 packages) into target/msys2; the result is target/dist/futschi-windows-x86_64.zip,
or with another --profile, such as release-z, futschi-windows-x86_64-z.zip.
"""

import argparse
import hashlib
import http.client
import os
import re
import shutil
import subprocess
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path

# Tried one after the other: the first picks a mirror each time, the last is MSYS2's own server.
SERVERS = [
    "https://mirror.msys2.org/mingw/clang64/",
    "https://mirror.msys2.org/mingw/clang64/",
    "https://repo.msys2.org/mingw/clang64/",
]
# Seconds without any data, and for a whole file, before the next server gets its turn.
SILENCE, PATIENCE = 20, 60
PREFIX = "mingw-w64-clang-x86_64-"
TARGET = "x86_64-pc-windows-gnullvm"
# libgphoto2, and what linking for Windows takes.
WANTED = [PREFIX + p for p in ("libgphoto2", "crt", "headers", "compiler-rt", "libunwind", "winpthreads")]
# Drivers to ship: PTP, which practically every camera speaks, over libusb.
DRIVERS = ["lib/libgphoto2/*/ptp2.dll", "lib/libgphoto2_port/*/usb1.dll"]

ROOT = Path(__file__).resolve().parent.parent
MSYS = ROOT / "target" / "msys2"
SYSROOT = MSYS / "clang64"
DIST = ROOT / "target" / "dist"


def profile():
    """The Cargo profile to build with, and what it adds to the names of the results."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--profile", default="release", choices=["release", "release-2", "release-z"])
    name = parser.parse_args().profile
    return name, name.removeprefix("release")


def fetch(name):
    """Downloads a file, from the next server if one drops the connection or is too slow."""
    for server in SERVERS:
        last = server == SERVERS[-1]
        data, start = bytearray(), time.monotonic()
        try:
            with urllib.request.urlopen(server + name, timeout=SILENCE) as answer:
                size = answer.length
                while part := answer.read1(1 << 16):
                    data += part
                    # The last one may take its time, for slow connections.
                    if not last and time.monotonic() - start > PATIENCE:
                        raise TimeoutError("too slow")
            if size not in (None, len(data)):
                raise ConnectionError("the connection was closed too early")
            return bytes(data)
        except (OSError, http.client.HTTPException) as error:
            if last:
                raise SystemExit(f"{name} can't be downloaded: {error}")
            print(f"  trying {name} again: {error}")


def extract(archive: Path, to: Path):
    # tar knows zstd on every current distribution; Python only since 3.14.
    subprocess.run(["tar", "-xf", archive, "-C", to], check=True)


def packages():
    """Every package's fields, by name and by what it provides."""
    found, provided = {}, {}
    with tempfile.TemporaryDirectory() as temp:
        db = Path(temp) / "clang64.db"
        db.write_bytes(fetch("clang64.db"))
        extract(db, temp)
        for desc in sorted(Path(temp).glob("*/desc")):
            fields = {}
            for block in desc.read_text(encoding="utf-8").split("\n\n"):
                key, _, value = block.strip().partition("\n")
                fields[key.strip("%")] = value.splitlines()
            found[fields["NAME"][0]] = fields
            for name in fields.get("PROVIDES", []):
                provided.setdefault(re.split("[<>=]", name)[0], fields)
    return found, provided


def install():
    """Unpacks the wanted packages and what they depend on."""
    found, provided = packages()
    todo, chosen = list(WANTED), {}
    while todo:
        name = re.split("[<>=]", todo.pop())[0]
        fields = found.get(name) or provided[name]
        if fields["NAME"][0] not in chosen:
            chosen[fields["NAME"][0]] = fields
            todo += fields.get("DEPENDS", [])
    stamp, versions = MSYS / "installed", "\n".join(sorted(f["FILENAME"][0] for f in chosen.values()))
    if stamp.exists() and stamp.read_text() == versions:
        return
    shutil.rmtree(MSYS, ignore_errors=True)
    MSYS.mkdir(parents=True)
    for fields in chosen.values():
        name = fields["FILENAME"][0]
        print("  fetching", name)
        data = fetch(name)
        if hashlib.sha256(data).hexdigest() != fields["SHA256SUM"][0]:
            raise SystemExit(f"{name} is damaged: its checksum is wrong")
        archive = MSYS / name
        archive.write_bytes(data)
        extract(archive, MSYS)
        archive.unlink()
    stamp.write_text(versions)


def build(profile):
    linker = MSYS / "clang"
    [resources] = SYSROOT.glob("lib/clang/*")
    flags = f'--target=x86_64-w64-mingw32 --sysroot="{SYSROOT}" -L"{SYSROOT}/lib" -B"{SYSROOT}/lib"'
    flags += f' -fuse-ld=lld -rtlib=compiler-rt -resource-dir="{resources}" -Wno-unused-command-line-argument'
    linker.write_text(f'#!/bin/sh\nexec clang {flags} "$@"\n')
    linker.chmod(0o755)
    suffix = TARGET.replace("-", "_")
    env = os.environ | {
        f"CARGO_TARGET_{suffix.upper()}_LINKER": str(linker),
        f"CARGO_TARGET_{suffix.upper()}_RUSTFLAGS": f"-Cdlltool={shutil.which('llvm-dlltool')}",
    }
    subprocess.run(["cargo", "build", "--profile", profile, "--locked", "--target", TARGET], cwd=ROOT, env=env, check=True)


def imports(file):
    out = subprocess.run(["llvm-objdump", "-p", file], check=True, capture_output=True, text=True).stdout
    return re.findall(r"DLL Name: (\S+)", out)


def exports(file):
    out = subprocess.run(["llvm-readobj", "--coff-exports", file], check=True, capture_output=True, text=True).stdout
    return set(re.findall(r"^\s*Name: (\S+)", out, re.M))


def has_icon(file):
    out = subprocess.run(["llvm-readobj", "--coff-resources", file], check=True, capture_output=True, text=True).stdout
    return "Type: GROUP_ICON" in out


def check_closed(suffix):
    """Stops if futschi runs from the folder to replace: Windows would only let part of it be deleted."""
    program = DIST / f"futschi-windows-x86_64{suffix}" / "futschi.exe"
    try:
        # Changes nothing; Windows refuses it for a program that is running.
        with program.open("r+b"):
            pass
    except FileNotFoundError:
        pass
    except PermissionError:
        raise SystemExit(f"Close futschi first, then build again: {program} is in use")


def pack(profile, suffix):
    name = "futschi-windows-x86_64" + suffix
    out = DIST / name
    # Again, because it may have been started during the build.
    check_closed(suffix)
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    todo = [shutil.copy2(ROOT / "target" / TARGET / profile / "futschi.exe", out)]
    if not has_icon(todo[0]):
        raise SystemExit("futschi.exe has no icon; see build.rs")
    for pattern in DRIVERS:
        [driver] = SYSROOT.glob(pattern)
        to = out / driver.relative_to(SYSROOT)
        to.parent.mkdir(parents=True)
        todo.append(shutil.copy2(driver, to))
    # Every DLL that isn't Windows' own goes next to the program.
    while todo:
        for dll in imports(todo.pop()):
            source = SYSROOT / "bin" / dll
            if source.exists() and not (out / dll).exists():
                todo.append(shutil.copy2(source, out))
    # Futschi loads libgphoto2 when it runs, so make sure that it is there with all that is needed.
    wanted = re.findall(r"^\s*(gp_\w+)\(.*;$", (ROOT / "src/camera/gp.rs").read_text(), re.M)
    there = exports(out / "libgphoto2-6.dll") | exports(out / "libgphoto2_port-12.dll")
    missing = [name for name in wanted if name not in there]
    if missing or len(wanted) < 20:
        raise SystemExit(f"libgphoto2 lacks {missing}")
    shutil.copytree(SYSROOT / "share/licenses", out / "licenses")
    shutil.copy2(ROOT / "README.md", out)
    shutil.copy2(ROOT / "LICENSE", out)
    archive = DIST / f"{name}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for file in sorted(out.rglob("*")):
            z.write(file, file.relative_to(DIST))
    print(archive, f"{archive.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    name, suffix = profile()
    check_closed(suffix)
    install()
    build(name)
    pack(name, suffix)
