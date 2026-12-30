# Futschi Help

Futschi shows the photos and videos on your Fujifilm camera and downloads the ones you select.
It never changes or deletes anything on the camera.

## Connecting the camera

1. On the camera, set **CONNECTION SETTING › CONNECTION MODE** to **USB CARD READER**.
2. Plug the camera into the computer and switch it on.
3. The dot at the top left turns green once the card has been read.

On Windows, the camera first needs another driver. How to install it is at the end of this page,
under "Windows doesn't let Futschi use the camera".

Just after the camera was switched on, reading a full card can take a minute or two. A card that
Futschi has seen before appears at once, so you can already look around and select. Otherwise,
photos and their thumbnails appear as folders are read; the camera may take some time to list a
folder first. Downloading works as soon as the card has been read.

## Selecting

- **Click** a photo to select it, and again to deselect it.
- **Shift+click** selects everything between the last photo you clicked and this one.
- **Select day** selects a whole day.
- **Select new** selects everything that is not in the target folder yet.
- The filter at the top shows **All**, only **New**, only **Photos** or only **Videos**.

A photo taken as RAW and JPEG is one tile, marked RAW+JPEG. A green check mark means that it is
already in the target folder.

## Downloading

1. At the bottom left, choose the folder for your photos.
2. In the settings, choose **RAW + JPEG**, only **JPEG** or only **RAW**. Photos that don't have the
   chosen format are skipped; videos are always included.
3. In the settings, choose whether to start with the oldest or newest photo.
4. Press **Download**.

Existing files are never overwritten. If another photo has the same name, the new one is saved
with a number, such as `DSCF1234-1.JPG`. A download that is stopped or fails leaves no unfinished
file, and what is missing stays selected, so you can press **Download** again.

## Large view

Double-click a photo to see it large. Turn the mouse wheel to zoom and drag to move around.
Videos can be downloaded but not played here.

Right-click a photo in the overview or in the large view to start **Slideshow forward** or
**Slideshow backward**. The slideshow follows the order and current filter of the overview, skips
videos and stops after the last photo. The interval starts only when the full-size photo has loaded.
Esc, closing the large view or an arrow key stops the slideshow.

## Keyboard

| Key | In the overview | In the large view |
|---|---|---|
| Arrow keys | Move between photos | Previous, next photo |
| Enter | Select or deselect | Select or deselect |
| Space | Open the large view | Close it |
| Esc | Clear the selection | Close it |
| Ctrl+A | Select all | |
| Ctrl+D | Select everything not yet downloaded | |
| Ctrl+, | Settings | |
| F1 | This help | This help |

On a Mac, use Cmd instead of Ctrl.

## Settings

The gear at the top right opens the settings: light or dark appearance, the font size, German or
English, the files to download, whether downloads start with the oldest or newest photo and the
slideshow interval (3, 5, 10 or 30 seconds; 5 by default). Every change applies at once and is
remembered. **Clear thumbnail cache** deletes the thumbnails saved on this computer to free disk
space; it does not delete photos, or anything on the camera.

The name of the camera appears when you point at the dot at the top left.

## Quitting

The X at the top right closes Futschi. A running download is stopped without leaving an unfinished
file, and the connection to the camera is closed properly.

## Supported cameras

Futschi has been tested with the **X100V**. These Fujifilm cameras should work too, because the
camera library it uses (libgphoto2) knows them:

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

Models that are not listed may work as well. With some old models, downloads may fail.

## If something doesn't work

**Futschi says that libgphoto2 is missing.** On Linux it needs this camera library. Install it with
- `sudo pacman -S libgphoto2` on Arch, 
- `sudo dnf install libgphoto2` on Fedora
- `sudo apt install libgphoto2-6t64` on Ubuntu 24.04

On a Mac, download Futschi.app again. If you installed Futschi with `cargo install`, enter
`brew install libgphoto2` in the Terminal.

On Windows, unpack the whole zip and start futschi.exe from there: it needs the other files next to it.

**Futschi doesn't start on a Mac.** Macs refuse it at first, because it is not registered with Apple.

- Try to open it, then go to System Settings › Privacy & Security and choose **Open Anyway**.
- If the Mac says that Futschi is damaged, download it again. If the message stays, enter
  `xattr -dr com.apple.quarantine /Applications/Futschi.app` in the Terminal. This turns off Apple's
  check for Futschi, so only do it with a file from the release page.
- If the Mac says that Futschi is not supported, Futschi doesn't run on it: it needs an Apple
  processor, M1 or later, and macOS 14 or later. There is no version for Intel Macs.
- If nothing happens, enter `/Applications/Futschi.app/Contents/MacOS/futschi` in the Terminal. It
  shows what went wrong.

**Futschi doesn't start on Windows.** Windows warns about it at first, because it is not signed.
Futschi needs a 64-bit Windows 10 or later.

- If a blue window says "Windows protected your PC", choose **More info**, then **Run anyway**. Only do
  it with a file from the release page.
- If Smart App Control blocks Futschi, Windows allows no exception for a single app. You can only turn
  Smart App Control off, in Windows Security › App & browser control. This turns it off for all apps,
  and some versions of Windows only turn it on again after a reset.
- If Windows says that a `.dll` file is missing, unpack the whole zip again and start futschi.exe from
  the new folder. To start it from the desktop, make a shortcut; don't move futschi.exe itself.
- If futschi.exe is gone after unpacking, the virus scanner may have removed it. Look in Windows
  Security › Virus & threat protection › Protection history.

**The camera is not found.** Check the connection mode above. The camera only uses a new mode
after you unplug it and plug it in again. Try another cable or a USB port directly on the computer.

**The camera can't be opened.** Another program may be using it. Close other photo programs, then
plug the camera in again. On a Mac, these are often Photos or Image Capture.
If closing them doesn't help, enter `killall ptpcamerad` in the Terminal and try again.

**Windows doesn't let Futschi use the camera.** Windows' own camera driver keeps other programs
out. Replace it with the WinUSB driver. You only do this once, and need administrator rights for it.
After that, Explorer and other photo programs no longer see the camera over USB, until you undo it.

1. Plug the camera in, in the connection mode above, and switch it on.
2. Download [Zadig](https://zadig.akeo.ie) and start it. It needs no installation.
3. Turn on **Options › List All Devices**; without it, the list is empty.
4. Choose the camera from the list. The X100V is called **USB PTP Camera** there.
5. Check the **USB ID**: it has to start with `04CB`, which stands for Fujifilm. With any other
   device, such as the mouse or the webcam, you would stop that one from working.
6. Leave **WinUSB** to the right of the arrow and click **Replace Driver**. Wait until Zadig reports
   success; this can take a few minutes.
7. Unplug the camera, plug it in again and start Futschi again.

If it worked, the Device Manager shows the camera under **Universal Serial Bus devices** instead of
**Portable Devices**. To undo it, right-click the camera there, choose **Uninstall device**, tick the
box that also removes the driver, and plug the camera in again.

**The camera refuses to hand over photos.** Switch it off and on again.

**Photos are missing.** HEIF photos (`.HIF`), which newer cameras can take, are not shown yet.
