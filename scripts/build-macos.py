#!/usr/bin/env python3
"""Builds Futschi.app for macOS on Linux, for Apple processors.

Needs llvm. libgphoto2 and what it uses come ready-made from Homebrew into
target/macos; the result is target/dist/futschi-macos-arm64.zip,
or with another --profile, such as release-z, futschi-macos-arm64-z.zip.
"""

import argparse
import hashlib
import io
import os
import plistlib
import re
import shutil
import subprocess
import tarfile
import tomllib
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# The macOS that Homebrew built these libraries for, and so the oldest that Futschi runs on.
MACOS = "14.0"
TARGET = "aarch64-apple-darwin"
# The last versions made for macOS 14, with the checksums of the packages.
PACKAGES = {
    "libgphoto2": "0226cc48342dcfeb60659c0fcd1f5f53bc91b47fdf40de4918b6646c43edca52",  # 2.5.34
    "libtool": "6d51bf4ccdbc2a0cb7c23d71edc885130c955193ce6f388ab77411f8ebd4305a",  # 2.6.2
    "gettext": "f9ea4eed738746ea4150a4f83e8dd11ca21ca3de5bb113995c25eec409bb5749",  # 1.0
    "libexif": "3efa42a370d416f5f9ea9bceed5bfbee25b7110e2b6d299af448bf877e665401",  # 0.6.26
    "libusb": "74fa9ed0291e2d3e7827a06ea836a57c96d8861a7079544d47be231f08eb4c02",  # 1.0.30
    "jpeg-turbo": "0d248d272a2e9d4f3442ce8d82c2df322079e77a76011cf75cb18d7114e78655",  # 3.2.0
}
# Drivers to ship: PTP, which practically every camera speaks, over libusb.
DRIVERS = {"camlibs": "lib/libgphoto2/*/ptp2.so", "iolibs": "lib/libgphoto2_port/*/usb1.so"}
# Signs programs without a Mac; Apple processors run nothing unsigned.
SIGNER = "apple-codesign-0.29.0-x86_64-unknown-linux-musl"
SIGNER_URL = f"https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign/0.29.0/{SIGNER}.tar.gz"
SIGNER_SHA256 = "dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002"

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "target" / "macos"
LIBRARIES = WORK / "arm64"
DIST = ROOT / "target" / "dist"
# Where a program in the bundle finds the libraries.
INSIDE = "@executable_path/../Frameworks/"


def profile():
    """The Cargo profile to build with, and what it adds to the names of the results."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--profile", default="release", choices=["release", "release-2", "release-z"])
    name = parser.parse_args().profile
    return name, name.removeprefix("release")


def fetch(url, sha256, headers={}):
    kept = WORK / "downloads" / sha256
    if kept.exists():
        return kept.read_bytes()
    print("  fetching", url)
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=120) as answer:
        data = answer.read()
    if hashlib.sha256(data).hexdigest() != sha256:
        raise SystemExit(f"{url} is damaged: its checksum is wrong")
    kept.parent.mkdir(parents=True, exist_ok=True)
    part = kept.with_suffix(".part")
    part.write_bytes(data)
    part.rename(kept)
    return data


def bottle(name, sha256):
    # Homebrew's packages are public, but the server wants a token all the same.
    url = f"https://ghcr.io/v2/homebrew/core/{name}/blobs/sha256:{sha256}"
    return fetch(url, sha256, {"Authorization": "Bearer QQ=="})


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def imports(file):
    """The libraries a program or library loads."""
    lines = run("llvm-objdump", "--macho", "--dylibs-used", file).splitlines()[1:]
    return [line.split(" (")[0].strip() for line in lines]


def install():
    """Unpacks the packages into one directory and lets the libraries find each other in a bundle."""
    root = LIBRARIES
    shutil.rmtree(root, ignore_errors=True)
    wanted = re.compile(r"(lib/[^/]*\.dylib|lib/libgphoto2.*\.so)")
    legal = re.compile(r"(COPYING|LICENSE)[^/]*")
    for name, sha256 in PACKAGES.items():
        with tarfile.open(fileobj=io.BytesIO(bottle(name, sha256))) as tar:
            for member in tar:
                # name/version/path
                path = member.name.split("/", 2)[-1]
                if wanted.fullmatch(path):
                    member.name = path
                elif legal.fullmatch(path):
                    member.name = f"licenses/{name}/{path}"
                else:
                    continue
                tar.extract(member, root, filter="data")
    for file in [*root.glob("lib/*.dylib"), *(f for d in DRIVERS.values() for f in root.glob(d))]:
        if file.is_symlink():
            continue
        file.chmod(0o755)
        # A library's own name comes with them; it has to keep the one that the others load it by.
        renames = [(i, INSIDE + Path(i).name) for i in imports(file) if i.startswith("@@")]
        own = ["-id", renames[0][1]] if file.suffix == ".dylib" else []
        run("llvm-install-name-tool", *own, *(a for r in renames for a in ("-change", *r)), file)


def stubs():
    """Stands in for Apple's SDK, which is only for Macs: says where macOS keeps its libraries.

    What is in them stays open, so macOS looks the names up when the program starts.
    """
    sdk = WORK / "sdk"
    shutil.rmtree(sdk, ignore_errors=True)
    frameworks = """AppKit ApplicationServices AudioToolbox AVFoundation AVKit Carbon CoreAudio CoreFoundation
        CoreGraphics CoreMedia CoreServices CoreText CoreVideo Foundation ImageIO IOKit IOSurface MediaPlayer Metal
        Network QuartzCore Security ServiceManagement UniformTypeIdentifiers""".split()
    files = {}
    for name in frameworks:
        version = "C" if name in ("AppKit", "Foundation") else "A"
        at = f"/System/Library/Frameworks/{name}.framework"
        files[f"{at}/{name}.tbd"] = f"{at}/Versions/{version}/{name}"
    for name, real in {"System": "System.B", "c": "System.B", "m": "System.B", "objc": "objc.A", "iconv": "iconv.2"}.items():
        files[f"/usr/lib/lib{name}.tbd"] = f"/usr/lib/lib{real}.dylib"
    for file, installed in files.items():
        path = sdk / file[1:]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos ]\n"
            f"install-name: '{installed}'\n...\n"
        )
    return sdk


def build(sdk, profile):
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    [linker] = sysroot.glob("lib/rustlib/*/bin/rust-lld")
    suffix = TARGET.replace("-", "_")
    flags = ["-Clinker-flavor=ld64.lld", "-Clink-arg=-undefined", "-Clink-arg=dynamic_lookup"]
    env = os.environ | {
        "SDKROOT": str(sdk),
        "MACOSX_DEPLOYMENT_TARGET": MACOS,
        f"CARGO_TARGET_{suffix.upper()}_LINKER": str(linker),
        f"CARGO_TARGET_{suffix.upper()}_RUSTFLAGS": " ".join(flags),
    }
    subprocess.run(["cargo", "build", "--profile", profile, "--locked", "--target", TARGET], cwd=ROOT, env=env, check=True)


def signer():
    tool = WORK / SIGNER / "rcodesign"
    if not tool.exists():
        with tarfile.open(fileobj=io.BytesIO(fetch(SIGNER_URL, SIGNER_SHA256))) as tar:
            tar.extractall(WORK, filter="data")
    return tool


def pack(profile, suffix):
    root, name = LIBRARIES, f"futschi-macos-arm64{suffix}"
    out = DIST / name
    shutil.rmtree(out, ignore_errors=True)
    contents = out / "Futschi.app" / "Contents"
    for part in ("MacOS", "Frameworks", *(f"Resources/{d}" for d in DRIVERS)):
        (contents / part).mkdir(parents=True)
    todo = [Path(shutil.copy2(ROOT / "target" / TARGET / profile / "futschi", contents / "MacOS"))]
    for kind, pattern in DRIVERS.items():
        [driver] = root.glob(pattern)
        todo.append(Path(shutil.copy2(driver, contents / "Resources" / kind)))
    while todo:
        for used in imports(todo.pop()):
            if used.startswith(INSIDE):
                library = contents / "Frameworks" / Path(used).name
                if not library.exists():
                    todo.append(Path(shutil.copy2(root / "lib" / library.name, library)))
            elif not used.startswith(("/usr/lib/", "/System/")):
                raise SystemExit(f"{used} is not in the bundle")
    # Futschi loads libgphoto2 when it runs, so make sure that it is there with all that is needed.
    wanted = re.findall(r"^\s*(gp_\w+)\(.*;$", (ROOT / "src/camera/gp.rs").read_text(), re.M)
    [library] = contents.glob("Frameworks/libgphoto2.6.dylib")
    [port] = contents.glob("Frameworks/libgphoto2_port.*.dylib")
    there = {line.split()[-1] for file in (library, port) for line in run("llvm-nm", "-g", "-U", file).splitlines() if line}
    missing = [name for name in wanted if f"_{name}" not in there]
    if missing or len(wanted) < 20:
        raise SystemExit(f"libgphoto2 lacks {missing}")
    shutil.copytree(root / "licenses", contents / "Resources/licenses")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
    info = {
        "CFBundleDevelopmentRegion": "en",
        "CFBundleExecutable": "futschi",
        "CFBundleIdentifier": "app.futschi.Futschi",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleLocalizations": ["en", "de"],
        "CFBundleName": "Futschi",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSApplicationCategoryType": "public.app-category.photography",
        "LSMinimumSystemVersion": MACOS,
        "NSHighResolutionCapable": True,
    }
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    run(signer(), "sign", out / "Futschi.app")
    shutil.copy2(ROOT / "README.md", out)
    shutil.copy2(ROOT / "LICENSE", out)
    archive = DIST / f"{name}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for file in sorted(out.rglob("*")):
            z.write(file, file.relative_to(DIST))
    print(archive, f"{archive.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    name, suffix = profile()
    with ThreadPoolExecutor() as pool:
        list(pool.map(lambda p: bottle(*p), PACKAGES.items()))
    install()
    signer()
    build(stubs(), name)
    pack(name, suffix)
