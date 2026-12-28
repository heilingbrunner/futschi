# Futschi

Shows the photos on a Fujifilm X100V plugged in by USB and downloads the ones you select.
It never deletes or changes anything on the camera.

On the camera, set CONNECTION SETTING › CONNECTION MODE to **USB CARD READER**, then plug it in.

| Key | |
|---|---|
| Click, Shift+click | Select, select a range |
| Ctrl+A, Esc | Select all, none |
| Double-click, Space | Large view |
| Arrow keys, Enter | Move, select |
| Ctrl+, | Settings: light or dark, target folder, file format |

## Installing

**Linux** needs libgphoto2: `libgphoto2` on Arch and Fedora, `libgphoto2-6t64` on Ubuntu 24.04.

**macOS** needs `brew install libgphoto2`. macOS opens cameras by itself; if Futschi says that
the camera can't be opened, close Photos and Image Capture.

**Windows** needs nothing else installed, but its own camera driver keeps other programs out. Give
the camera the WinUSB driver with [Zadig](https://zadig.akeo.ie). After that, Windows itself no
longer shows the camera until you remove the driver in the Device Manager.

The camera has only been tried on Linux so far.

## Building

Needs [rustup](https://rustup.rs), clang, pkg-config and libgphoto2 with its headers.

```sh
cargo run --release                       # the app
cargo run -- --fake ~/Pictures/some-day   # a folder instead of a camera
cargo test                                # without a camera
cargo test real_camera -- --ignored --test-threads=1   # with one
scripts/build-windows.py                  # Windows, from Linux; also needs lld and llvm
```

`.github/workflows/release.yml` builds Linux, Windows and macOS on GitHub for every `v*` tag.
