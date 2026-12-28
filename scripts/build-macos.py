#!/usr/bin/env python3
"""Builds Futschi.app for macOS on Linux, for Apple and for Intel processors.

Needs clang, llvm and pkg-config. libgphoto2 and what it uses come ready-made from Homebrew into
target/macos; the results are target/dist/futschi-macos-arm64.zip and futschi-macos-x86_64.zip,
or with another --profile, such as release-z, futschi-macos-arm64-z.zip and so on.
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
TARGETS = {"arm64": "aarch64-apple-darwin", "x86_64": "x86_64-apple-darwin"}
# The last versions made for macOS 14 on both processors, with the checksums of the two packages.
PACKAGES = {
    "libgphoto2": (  # 2.5.34
        "0226cc48342dcfeb60659c0fcd1f5f53bc91b47fdf40de4918b6646c43edca52",
        "e81e4aaad77b4932523fcc35cbaf7d9990effb5918dd98d572a71463a3b7433d",
    ),
    "libtool": (  # 2.6.2
        "6d51bf4ccdbc2a0cb7c23d71edc885130c955193ce6f388ab77411f8ebd4305a",
        "616479dd74d4824d290395c2551ce07c69a715b92bb3901c1438ad734e2e45d0",
    ),
    "gettext": (  # 1.0
        "f9ea4eed738746ea4150a4f83e8dd11ca21ca3de5bb113995c25eec409bb5749",
        "2cc112cce103be3beb13cc8ba67f521d4e972c4082fd69868d34920d63120c09",
    ),
    "libexif": (  # 0.6.26
        "3efa42a370d416f5f9ea9bceed5bfbee25b7110e2b6d299af448bf877e665401",
        "020318b7bd815dfed8dddefa9e824123b61f3b19b8f574fba91dab98053ddbb1",
    ),
    "libusb": (  # 1.0.30
        "74fa9ed0291e2d3e7827a06ea836a57c96d8861a7079544d47be231f08eb4c02",
        "1387aea9bbed3a1e57884b5b43166fc83cfdae415e5f3803a8259ff77a4ba613",
    ),
    "jpeg-turbo": (  # 3.2.0
        "0d248d272a2e9d4f3442ce8d82c2df322079e77a76011cf75cb18d7114e78655",
        "c1a02c5e74d687402700645d60f7045485d88ed9f2f615d301d1b081ad1e1f66",
    ),
}
# Drivers to ship: PTP, which practically every camera speaks, over libusb.
DRIVERS = {"camlibs": "lib/libgphoto2/*/ptp2.so", "iolibs": "lib/libgphoto2_port/*/usb1.so"}
# Signs programs without a Mac; Apple processors run nothing unsigned.
SIGNER = "apple-codesign-0.29.0-x86_64-unknown-linux-musl"
SIGNER_URL = f"https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign/0.29.0/{SIGNER}.tar.gz"
SIGNER_SHA256 = "dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002"

ROOT = Path(__file__).resolve().parent.parent
WORK = ROOT / "target" / "macos"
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


def install(arch):
    """Unpacks the packages into one directory and lets the libraries find each other in a bundle."""
    root = WORK / arch
    shutil.rmtree(root, ignore_errors=True)
    wanted = re.compile(r"(include/.*|lib/[^/]*\.dylib|lib/pkgconfig/.*|lib/libgphoto2.*\.so)")
    legal = re.compile(r"(COPYING|LICENSE)[^/]*")
    for name, sums in PACKAGES.items():
        with tarfile.open(fileobj=io.BytesIO(bottle(name, sums[list(TARGETS).index(arch)]))) as tar:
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
    for file in root.glob("lib/pkgconfig/*.pc"):
        text = re.sub(r"@@HOMEBREW_CELLAR@@/[^/\s]+/[^/\s]+|@@HOMEBREW_PREFIX@@/opt/[^/\s]+", str(root), file.read_text())
        file.write_text(text)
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
            "--- !tapi-tbd\ntbd-version: 4\ntargets: [ arm64-macos, x86_64-macos ]\n"
            f"install-name: '{installed}'\n...\n"
        )
    return sdk


def build(sdk, profile):
    sysroot = Path(run("rustc", "--print", "sysroot").strip())
    [linker] = sysroot.glob("lib/rustlib/*/bin/rust-lld")
    env = os.environ | {"SDKROOT": str(sdk), "MACOSX_DEPLOYMENT_TARGET": MACOS}
    command = ["cargo", "build", "--profile", profile, "--locked"]
    for arch, target in TARGETS.items():
        suffix = target.replace("-", "_")
        flags = ["-Clinker-flavor=ld64.lld", "-Clink-arg=-undefined", "-Clink-arg=dynamic_lookup"]
        env |= {
            f"CARGO_TARGET_{suffix.upper()}_LINKER": str(linker),
            f"CARGO_TARGET_{suffix.upper()}_RUSTFLAGS": " ".join(flags),
            f"PKG_CONFIG_ALLOW_CROSS_{suffix}": "1",
            f"PKG_CONFIG_LIBDIR_{suffix}": str(WORK / arch / "lib/pkgconfig"),
            # Only for the C headers: Linux and macOS agree on the types that libgphoto2 uses.
            f"BINDGEN_EXTRA_CLANG_ARGS_{suffix}": "--target=x86_64-unknown-linux-gnu",
        }
        command += ["--target", target]
    subprocess.run(command, cwd=ROOT, env=env, check=True)


def signer():
    tool = WORK / SIGNER / "rcodesign"
    if not tool.exists():
        with tarfile.open(fileobj=io.BytesIO(fetch(SIGNER_URL, SIGNER_SHA256))) as tar:
            tar.extractall(WORK, filter="data")
    return tool


def pack(arch, profile, suffix):
    root, name = WORK / arch, f"futschi-macos-{arch}{suffix}"
    out = DIST / name
    shutil.rmtree(out, ignore_errors=True)
    contents = out / "Futschi.app" / "Contents"
    for part in ("MacOS", "Frameworks", *(f"Resources/{d}" for d in DRIVERS)):
        (contents / part).mkdir(parents=True)
    todo = [Path(shutil.copy2(ROOT / "target" / TARGETS[arch] / profile / "futschi", contents / "MacOS"))]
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
    # The linker leaves unknown names to macOS, so make sure that none of them was libgphoto2's.
    missing = re.findall(r"\b_gp_\w+ \(dynamically looked up\)", run("llvm-nm", "-m", "-u", contents / "MacOS/futschi"))
    if missing:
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
    archive = DIST / f"{name}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
        for file in sorted(out.rglob("*")):
            z.write(file, file.relative_to(DIST))
    print(archive, f"{archive.stat().st_size / 1e6:.0f} MB")


if __name__ == "__main__":
    name, suffix = profile()
    with ThreadPoolExecutor() as pool:
        list(pool.map(lambda p: bottle(*p), [(n, s) for n, sums in PACKAGES.items() for s in sums]))
    for arch in TARGETS:
        install(arch)
    signer()
    build(stubs(), name)
    for arch in TARGETS:
        pack(arch, name, suffix)
