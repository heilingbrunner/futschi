# Futschi

Shows the photos on a Fujifilm X100V plugged in by USB and downloads the ones you select.
It never deletes or changes anything on the camera. The app speaks English and German.

On the camera, set CONNECTION SETTING › CONNECTION MODE to **USB CARD READER**, then plug it in.

| Key | |
|---|---|
| Click, Shift+click | Select, select a range |
| Ctrl+A, Esc | Select all, none |
| Double-click, Space | Large view |
| Arrow keys, Enter | Move, select |
| Ctrl+, | Settings: light or dark, language, target folder, file format |
| F1 | Help in the browser, from [help.md](help.md) or [help.de.md](help.de.md) |

## Supported cameras

Only the **X100V** has been tried. Futschi opens any camera that libgphoto2 can read over USB (PTP);
version 2.5.34 lists these from Fujifilm:

| Series | Models |
|---|---|
| X100 | X100F, X100V, X100VI |
| X-T | X-T1, X-T2, X-T3, X-T4, X-T5, X-T10, X-T20, X-T30 |
| X-H, X-Pro | X-H1, X-H2, X-H2S, X-Pro2, X-Pro3 |
| X-E, X-S, X-M, X-A | X-E1, X-E2, X-E3, X-E4, X-E5, X-S10, X-M1, X-M5, X-A2, X-A5 |
| GFX | GFX 50S, GFX 50R, GFX100, GFX100 II, GFX 100S |
| X compact | X10, X20, X30, X70, XF1, X-S1 |
| FinePix A, AV, E | A220, A330, A610, A800, A820, A920, AV-150, E900 |
| FinePix F | F20, F30, F31fd, F40fd, F50fd, F60fd, F70 EXR, F80EXR, F100fd, F200 EXR |
| FinePix S, SL, HS | S100fs, S1000fd, S1500, S1800, S2000HD, S2500HD, S2950, S2980, S4200, S4300, S4850, S5700, S5800, S6500fd, S7000, S8600, S9500, SL1000, HS30EXR |
| FinePix others | H20EXR, JX370, S5 Pro, T200, Z35, Z100fd, Z700EXR |

Other models may work through libgphoto2's generic PTP driver.

- HEIF photos (`.HIF`), which newer models can take, are not shown yet.
- The camera has to support reading files in parts (PTP GetPartialObject). Some old models may not,
  and then downloads fail.
- On cameras that aren't 3:2, such as the GFX, thumbnails of photos without a JPEG are cropped a
  little. The files are not affected.

## Installing

**Linux** needs libgphoto2: `libgphoto2` on Arch and Fedora, `libgphoto2-6t64` on Ubuntu 24.04.

**macOS** 14 or later needs nothing else installed. Which file to take depends on the processor,
shown under Apple menu › **About This Mac**:

| Processor | File | Rust target |
|---|---|---|
| Apple M1 and later | `futschi-macos-arm64.zip` | `aarch64-apple-darwin` |
| Intel | `futschi-macos-x86_64.zip` | `x86_64-apple-darwin` |

`arm64` and `aarch64` are two names for the same thing: Apple uses the first, Rust the second.

The app is not registered with Apple, so macOS refuses it the first time; allow it in System
Settings › Privacy & Security with **Open Anyway**. macOS opens cameras by itself; if Futschi says
that the camera can't be opened, close Photos and Image Capture.

**Windows** needs nothing else installed, but its own camera driver keeps other programs out. Give
the camera the WinUSB driver with [Zadig](https://zadig.akeo.ie). After that, Windows itself no
longer shows the camera until you remove the driver in the Device Manager.

The camera has only been tried on Linux so far, and the macOS app has not been started on a Mac yet.

## Building

Needs [rustup](https://rustup.rs), clang, pkg-config and libgphoto2 with its headers.

```sh
cargo run --release                       # the app
cargo run -- --fake ~/Pictures/some-day   # a folder instead of a camera
cargo install --path . --root ~/.local    # install into ~/.local/bin, on Linux and macOS; Windows: see below
cargo test                                # without a camera
cargo test real_camera -- --ignored --test-threads=1   # with one
scripts/build-linux.py                    # Linux; all three put their results into target/dist
scripts/build-windows.py                  # Windows, from Linux; also needs lld and llvm
scripts/build-macos.py                    # macOS, from Linux; also needs llvm
scripts/build-linux.py --profile release-z   # optimized for size; release-2 is level 2; the same for all three
```

`cargo install` installs for the system it runs on:

- **macOS** needs `brew install libgphoto2 pkgconf` first. The result is a plain program, not a
  Futschi.app.
- **Windows** needs [MSYS2](https://www.msys2.org) with these packages, and `C:\msys64\clang64\bin`
  in the `PATH`, for building and for running:

  ```sh
  pacman -S mingw-w64-clang-x86_64-{clang,lld,pkgconf,libgphoto2}
  ```

  Then, in PowerShell:

  ```powershell
  cargo install --path . --root "$HOME\.local" --target x86_64-pc-windows-gnullvm
  ```

  For Futschi to find the camera, copy the folders `libgphoto2` and `libgphoto2_port` from
  `C:\msys64\clang64\lib` into `.local\bin\lib` in your user folder.

`.github/workflows/release.yml` builds Linux, Windows and macOS on GitHub for every `v*` tag.


## All opt-level Options in Cargo


| opt-level | Primary Goal | Size Impact | Speed Impact | Compile Time |
|---|---|---|---|---|
| "0" | No optimizations (default for dev) | Largest | Slowest | Fastest |
| "1" | Basic optimizations | Large | Moderate | Fast |
| "2" | Some optimizations | Medium | Fast | Moderate |
| "3" | All speed optimizations (default for release) | Large (due to loop unrolling & inlining) | Fastest | Slow |
| "s" | Optimize for binary size | Small | Moderate to Fast | Slow |
| "z" | Optimize aggressively for binary size | Smallest (usually) | Moderate (disables vectorization) | Slow |
