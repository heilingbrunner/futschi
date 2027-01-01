# Futschi

Another application for loading images from a FUJIFILM camera

![Futschi showing the photos on a camera](https://raw.githubusercontent.com/heilingbrunner/futschi/master/assets/screenshot-1.png)

Shows the photos on a Fujifilm X100V plugged in by USB and downloads the ones you select.
It never deletes or changes anything on the camera. The app speaks English and German.

On the camera, set CONNECTION SETTING › CONNECTION MODE to **USB CARD READER**, then plug it in.

| Key                 |                                                                                |
| ------------------- | ------------------------------------------------------------------------------ |
| Click, Shift+click  | Select, select a range                                                         |
| Ctrl+A, Ctrl+D, Esc | Select all, select not downloaded, none                                        |
| Double-click, Space | Large view                                                                     |
| Right-click         | Start a forward or backward slideshow in the overview or large view             |
| Arrow keys, Enter   | Move, select                                                                   |
| Ctrl+,              | Settings: appearance, font size, language, format, download order, slideshow interval and thumbnail cache |
| F1                  | Help in the browser, from [help.en.md](help.en.md) or [help.de.md](help.de.md) |

## Supported cameras

Only the **X100V** has been tried. Futschi opens any camera that libgphoto2 can read over USB (PTP);
version 2.5.34 lists these from Fujifilm:

| Series             | Models                                                                                                                                          |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| X100               | X100F, X100V, X100VI                                                                                                                            |
| X-T                | X-T1, X-T2, X-T3, X-T4, X-T5, X-T10, X-T20, X-T30                                                                                               |
| X-H, X-Pro         | X-H1, X-H2, X-H2S, X-Pro2, X-Pro3                                                                                                               |
| X-E, X-S, X-M, X-A | X-E1, X-E2, X-E3, X-E4, X-E5, X-S10, X-M1, X-M5, X-A2, X-A5                                                                                     |
| GFX                | GFX 50S, GFX 50R, GFX100, GFX100 II, GFX 100S                                                                                                   |
| X compact          | X10, X20, X30, X70, XF1, X-S1                                                                                                                   |
| FinePix A, AV, E   | A220, A330, A610, A800, A820, A920, AV-150, E900                                                                                                |
| FinePix F          | F20, F30, F31fd, F40fd, F50fd, F60fd, F70 EXR, F80EXR, F100fd, F200 EXR                                                                         |
| FinePix S, SL, HS  | S100fs, S1000fd, S1500, S1800, S2000HD, S2500HD, S2950, S2980, S4200, S4300, S4850, S5700, S5800, S6500fd, S7000, S8600, S9500, SL1000, HS30EXR |
| FinePix others     | H20EXR, JX370, S5 Pro, T200, Z35, Z100fd, Z700EXR                                                                                               |

Other models may work through libgphoto2's generic PTP driver.

- HEIF photos (`.HIF`), which newer models can take, are not shown yet.
- The camera has to support reading files in parts (PTP GetPartialObject). Some old models may not,
  and then downloads fail.
- On cameras that aren't 3:2, such as the GFX, thumbnails of photos without a JPEG are cropped a
  little. The files are not affected.

## Installing

Download Futschi for Windows or Linux from the
[releases page](https://github.com/heilingbrunner/futschi/releases). There is no macOS version there yet,
because Futschi has not started on a Mac so far; what follows about macOS is for builds of your own.

**Linux** needs libgphoto2. Without it, Futschi only shows how to install it:

```sh
sudo pacman -S libgphoto2          # Arch
sudo dnf install libgphoto2        # Fedora
sudo apt install libgphoto2-6t64   # Ubuntu 24.04
```

To start it from the desktop's launcher, with its icon, run this in the unpacked folder:

```sh
install -Dm755 futschi -t ~/.local/bin
install -Dm644 futschi.desktop -t ~/.local/share/applications
install -Dm644 futschi.png -t ~/.local/share/icons/hicolor/256x256/apps
```

If it doesn't show up, log out and in again. `~/.local/bin` has to be in the `PATH`.

**macOS** 14 or later needs nothing else installed. The Mac needs an Apple processor, M1 or later, shown
under Apple menu › **About This Mac**; there is no version for Intel Macs. The file is
`futschi-macos-arm64.zip`.

The app is not registered with Apple, so macOS refuses it the first time; allow it in System
Settings › Privacy & Security with **Open Anyway**. If it still doesn't start:

| What happens                                      | What to do                                                                                                          |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| "Apple could not verify…", and no **Open Anyway** | Try to open the app once more, then look in Privacy & Security again: the button only shows for a while after a try |
| "Futschi is damaged and can't be opened"          | Download the zip again from the release page. If the message stays, remove the download mark, as below              |
| "not supported on this Mac", "Bad CPU type"       | Futschi needs an Apple processor, M1 or later; it doesn't run on Intel Macs                                         |
| It needs a newer macOS                            | Update to macOS 14 or later                                                                                         |
| Futschi says that libgphoto2 is missing           | Installed with `cargo install`: `brew install libgphoto2`. Futschi.app: download it again                           |
| Nothing, or it closes at once                     | Start it in the Terminal, as below, to see why                                                                      |

These are for the Terminal, with Futschi.app in the Applications folder. The first removes the mark
that macOS puts on downloads, and with it the check by Apple, so only do that with a file from the
release page. The second starts the app and shows any error.

```sh
xattr -dr com.apple.quarantine /Applications/Futschi.app
/Applications/Futschi.app/Contents/MacOS/futschi
```

macOS opens cameras by itself. If Futschi says that the camera can't be opened, close Photos and
Image Capture and plug the camera in again. If that doesn't help, run `killall ptpcamerad` in the
Terminal, which ends the part of macOS that holds the camera; macOS may start it again by itself.

**Windows** needs:

- 64-bit Windows 10 or 11 on an Intel or AMD processor; only Windows 11 has been tried
- the WinUSB driver for the camera, installed once as below, which takes administrator rights

libgphoto2 is in the zip. Unpack all of it and leave futschi.exe next to the other files; without
them, it doesn't start or says that libgphoto2 is missing.

Windows' own camera driver keeps other programs out, so replace it with WinUSB. After that, Explorer
and other photo programs no longer see the camera over USB, until you undo it.

1. Set the camera to **USB CARD READER**, as above, plug it in and switch it on.
2. Download [Zadig](https://zadig.akeo.ie) and start it. It needs no installation.
3. Turn on **Options › List All Devices**; without it, the list is empty.
4. Choose the camera from the list. The X100V is called **USB PTP Camera** there.
5. Check the **USB ID**: `04CB` stands for Fujifilm, and the X100V has `04CB` `02E5`. With any other
   device, such as the mouse or the webcam, you would stop that one from working.
6. Leave **WinUSB** to the right of the arrow and click **Replace Driver**. Wait until Zadig reports
   success; this can take a few minutes.
7. Unplug the camera, plug it in again and start Futschi.

If it worked, Windows no longer offers to do something when you plug the camera in, and the Device
Manager shows it under **Universal Serial Bus devices** instead of **Portable Devices**.

To undo it, right-click the camera in the Device Manager, choose **Uninstall device**, tick the box
that also removes the driver, and plug the camera in again.

The camera works on Linux and Windows. On a Mac, the app failed to start when first tried; the cause
is not known yet.

## Where files are stored

Downloaded photos and videos go into the target folder, chosen at the bottom left of the window. Until
you choose one, that is your Pictures folder. In the settings, choose the file format and whether
downloads start with the oldest or newest photo.

Futschi keeps no list of what it has downloaded. It looks for files of the same name and size directly
in the target folder, so a photo counts as new again when:

- its file was moved, also into a subfolder, or renamed, edited or deleted
- you choose another target folder
- the file format is RAW + JPEG and only one of its two files is there

Existing files are never overwritten: another photo of the same name gets a number, such as
`DSCF1234-1.JPG`.

Futschi's own files are in these folders:

|         | Settings                                | Cache: thumbnails, what is on the card |
| ------- | --------------------------------------- | -------------------------------------- |
| Linux   | `~/.config/futschi`                     | `~/.cache/futschi`                     |
| macOS   | `~/Library/Application Support/futschi` | `~/Library/Caches/futschi`             |
| Windows | `%APPDATA%\futschi`                     | `%LOCALAPPDATA%\futschi`               |

Use **Clear thumbnail cache** in the settings to free that space. Your photos and the camera are not
changed. Reading the card is still quick because its last listing is kept separately, but the
thumbnails are fetched again as they are shown.

Right-clicking a photo in the overview or large view opens forward and backward slideshow actions.
They follow the overview's current filter and order, skip videos and stop after the last photo. Each
interval starts after the full-size photo is loaded. Esc, closing the large view or an arrow key
stops it. The settings offer 3, 5, 10 or 30 seconds, with 5 seconds remembered as the default.

## Building

Needs [rustup](https://rustup.rs). The tests also need clang, pkg-config and libgphoto2 with its headers.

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

### Results of the release builds

The three scripts, and the "Build release" tasks in VS Code that start them, put everything into `target/dist`:

| For                     | `release`                     | `release-2`                     | `release-z`                     |
| ----------------------- | ----------------------------- | ------------------------------- | ------------------------------- |
| Windows                 | `futschi-windows-x86_64.zip`  | `futschi-windows-x86_64-2.zip`  | `futschi-windows-x86_64-z.zip`  |
| Linux                   | `futschi-linux-x86_64.tar.gz` | `futschi-linux-x86_64-2.tar.gz` | `futschi-linux-x86_64-z.tar.gz` |
| macOS, Apple processors | `futschi-macos-arm64.zip`     | `futschi-macos-arm64-2.zip`     | `futschi-macos-arm64-z.zip`     |

Next to each archive is a folder of the same name with the unpacked files. To try a Windows build, start
the futschi.exe in that folder; the one in `target/x86_64-pc-windows-gnullvm` lacks the DLLs it needs.

Building again replaces the earlier result, and `cargo clean` deletes them all, so copy what you want to
keep. Run only one of the scripts at a time, because they share the `target` folder.

### Release builds on Windows, with WSL

The three scripts in `scripts` only run on Linux. On Windows, use them in
[WSL](https://learn.microsoft.com/windows/wsl/install). Install what `build-windows.py` needs there once:

```sh
# Arch Linux; this also updates the rest of the system
sudo pacman -Syu --needed base-devel rustup clang lld llvm python zstd

# Ubuntu 24.04 or later
sudo apt update
sudo apt install build-essential rustup clang lld llvm python3 zstd
```

Then, still in WSL, go to the project's folder; `E:\Code\futschi`, for example, is `/mnt/e/Code/futschi` there:

```sh
cd /mnt/e/Code/futschi
rustup toolchain install                              # the Rust version in rust-toolchain.toml
python3 scripts/build-windows.py                      # target/dist/futschi-windows-x86_64.zip
python3 scripts/build-windows.py --profile release-z  # target/dist/futschi-windows-x86_64-z.zip
```

Start the scripts with `python3` as shown: if Git has checked them out with Windows line endings, they
don't start by themselves. The first build takes longer, because it also downloads libgphoto2 and
compiles all dependencies.

To also install the result, run the task **Install (Windows)** in VS Code. It builds in WSL, then copies
futschi.exe with its DLLs and camera drivers into `.local\bin` in your user folder. After a build,
`powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1` does only the copying.

### Installing with cargo

`cargo install` installs for the system it runs on:

- **Linux**: for the launcher and the icon, also install `futschi.desktop` and `futschi.png` from `assets`
  as under [Installing](#installing).
- **macOS**: the result is a plain program, not a Futschi.app, and needs `brew install libgphoto2`
  to talk to cameras.
- **Windows** needs [MSYS2](https://www.msys2.org) with these packages, and `C:\msys64\clang64\bin`
  in the `PATH`, for building and for running. If MSYS2 is in another folder, change the paths to match.
  Install the packages in an MSYS2 terminal:

  ```sh
  pacman -S mingw-w64-clang-x86_64-{clang,lld,llvm-tools,libgphoto2}
  ```

  Then, in PowerShell:

  ```powershell
  cargo install --path . --root "$HOME\.local" --target x86_64-pc-windows-gnullvm
  ```

  Futschi says that libgphoto2 is missing until you also copy the folders `libgphoto2` and
  `libgphoto2_port` from `C:\msys64\clang64\lib` into `.local\bin\lib` in your user folder.

### Making a release

GitHub checks every push to `master` (`.github/workflows/checks.yml`) and builds the releases
(`.github/workflows/release.yml`):

1. Raise `version` in `Cargo.toml`, run `cargo check`, which updates `Cargo.lock`, then commit and push both.
2. On GitHub, choose **Actions › Release › Run workflow**. Or push a tag with the same version:

   ```sh
   git tag v0.2.0
   git push github v0.2.0   # "github" is the name of the remote
   ```

3. Wait for the run to finish. Under **Releases** there is then a draft that only you can see. Try its
   files, edit the text and choose **Publish release**.

To only try the build, untick **Make a draft release** in step 2; the files are then attached to the run.
The macOS files are always only there. If a draft is no good, delete it and its tag, and start again.

### Working on issues with agents

Claude and Copilot can work on an issue on GitHub's servers. Both follow [CLAUDE.md](CLAUDE.md). Say in the
issue what should happen and when it is done, and use only one of them per issue:

|                 | Claude                                           | Copilot                                     |
| --------------- | ------------------------------------------------ | ------------------------------------------- |
| Start           | Write `@claude implement this` in the issue      | Choose **Copilot** under **Assignees**      |
| Result          | A branch, and a link that makes the pull request | A draft pull request                        |
| Checks          | Start with the pull request                      | Start with **Approve and run workflows**    |
| Ask for changes | `@claude` in a comment on the pull request       | `@copilot` in a comment on the pull request |
| Set up in       | `.github/workflows/claude.yml`                   | `.github/workflows/copilot-setup-steps.yml` |

Claude only answers the owner of the repository. It needs the [Claude GitHub App](https://github.com/apps/claude)
and the secret `CLAUDE_CODE_OAUTH_TOKEN`, which `claude setup-token` makes and which lasts a year.

Neither has a camera, so before merging, try changes to how Futschi talks to it yourself.


## All opt-level Options in Cargo


| opt-level | Primary Goal                                  | Size Impact                              | Speed Impact                      | Compile Time |
| --------- | --------------------------------------------- | ---------------------------------------- | --------------------------------- | ------------ |
| "0"       | No optimizations (default for dev)            | Largest                                  | Slowest                           | Fastest      |
| "1"       | Basic optimizations                           | Large                                    | Moderate                          | Fast         |
| "2"       | Some optimizations                            | Medium                                   | Fast                              | Moderate     |
| "3"       | All speed optimizations (default for release) | Large (due to loop unrolling & inlining) | Fastest                           | Slow         |
| "s"       | Optimize for binary size                      | Small                                    | Moderate to Fast                  | Slow         |
| "z"       | Optimize aggressively for binary size         | Smallest (usually)                       | Moderate (disables vectorization) | Slow         |

## License

Futschi is under the [MIT License](LICENSE). libgphoto2 and the other libraries in the Windows and macOS
packages have their own licenses; their texts come with each package.
