//! The real camera, through libgphoto2.
//!
//! This calls the C library directly because the `gphoto2` crate can only stop a transfer by
//! aborting it, after which an X100V refuses to hand over any file ("PTP Access Denied") until it
//! is switched off and on. Files are read in blocks instead, and a transfer stops between two.

use std::ffi::{CStr, CString, c_char, c_int, c_uchar, c_void};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::{ptr, slice};

use gp::CameraFileType;

use super::{Backend, CamError, Connector, Control, gp};
use crate::exif;
use crate::lang::Text;
use crate::model::{Kind, RemoteFile};
use crate::thumb::RawThumb;

/// Takes about 0.15 s, which is how long stopping can take.
const BLOCK: usize = 4 << 20;

pub struct GphotoConnector;

impl Connector for GphotoConnector {
    fn connect(&mut self) -> Result<Option<Box<dyn Backend>>, CamError> {
        if !gp::load() {
            return Err(CamError::NoLibrary);
        }
        // SAFETY: the pointers are fresh from libgphoto2 and owned by `camera`, which frees them.
        let (mut camera, code) = unsafe {
            let mut raw = ptr::null_mut();
            ok(gp::gp_camera_new(&mut raw)).map_err(|e| CamError::Other(describe(e)))?;
            let camera = GphotoCamera { raw, context: gp::gp_context_new(), node: None };
            // Looks for a camera by itself.
            let code = gp::gp_camera_init(camera.raw, camera.context);
            (camera, code)
        };
        match ok(code) {
            Ok(_) => {
                camera.node = camera.find_node();
                Ok(Some(Box::new(camera)))
            }
            Err(gp::GP_ERROR_MODEL_NOT_FOUND | gp::GP_ERROR_IO_USB_FIND) => Ok(None),
            Err(e) => Err(CamError::Other(describe(e))),
        }
    }
}

/// Used only on the thread that opened it; the raw pointers keep it from being sent elsewhere.
struct GphotoCamera {
    raw: *mut gp::Camera,
    context: *mut gp::GPContext,
    /// The USB device file, which goes when the camera does. Only Linux has one.
    node: Option<PathBuf>,
}

impl Drop for GphotoCamera {
    fn drop(&mut self) {
        // SAFETY: nothing uses the pointers after this.
        unsafe {
            gp::gp_camera_exit(self.raw, self.context);
            gp::gp_camera_unref(self.raw);
            gp::gp_context_unref(self.context);
        }
    }
}

/// libgphoto2 returns negative numbers for errors.
fn ok(code: c_int) -> Result<c_int, c_int> {
    if code < 0 { Err(code) } else { Ok(code) }
}

fn describe(code: c_int) -> Text {
    if code == gp::GP_ERROR {
        return Text::new(
            "the camera refused; switch it off and on if this goes on",
            "die Kamera hat abgelehnt; schalten Sie sie aus und wieder ein, wenn das so bleibt",
        );
    }
    // SAFETY: returns a static string for any number.
    let en = unsafe { CStr::from_ptr(gp::gp_result_as_string(code)) }.to_string_lossy();
    let de = match code {
        gp::GP_ERROR_IO | gp::GP_ERROR_IO_READ | gp::GP_ERROR_IO_WRITE => "Fehler bei der Übertragung",
        gp::GP_ERROR_IO_INIT => "Der USB-Anschluss kann nicht vorbereitet werden",
        gp::GP_ERROR_IO_USB_CLAIM => "Das USB-Gerät kann nicht belegt werden",
        gp::GP_ERROR_IO_LOCK => "Das Gerät ist gesperrt",
        gp::GP_ERROR_LIBRARY => "Ein Kameratreiber kann nicht geladen werden",
        gp::GP_ERROR_TIMEOUT => "Die Kamera antwortet nicht",
        gp::GP_ERROR_NOT_SUPPORTED => "Die Kamera unterstützt das nicht",
        gp::GP_ERROR_CAMERA_BUSY => "Die Kamera ist beschäftigt",
        gp::GP_ERROR_CAMERA_ERROR => "Die Kamera meldet einen Fehler",
        gp::GP_ERROR_CORRUPTED_DATA => "Die Daten sind beschädigt",
        gp::GP_ERROR_FILE_NOT_FOUND => "Die Datei ist nicht auf der Karte",
        gp::GP_ERROR_DIRECTORY_NOT_FOUND => "Der Ordner ist nicht auf der Karte",
        gp::GP_ERROR_NO_MEMORY => "Zu wenig Arbeitsspeicher",
        _ => return Text::same(en),
    };
    Text::new(en, de)
}

fn c_string(s: &str) -> Result<CString, CamError> {
    CString::new(s).map_err(|_| {
        CamError::Other(Text::new(
            "the camera uses a file name that can't be read",
            "die Kamera verwendet einen unlesbaren Dateinamen",
        ))
    })
}

/// A file object of libgphoto2, freed when dropped.
struct GpFile(*mut gp::CameraFile);

impl GpFile {
    fn in_memory() -> Result<GpFile, c_int> {
        let mut raw = ptr::null_mut();
        // SAFETY: `raw` is valid after success.
        ok(unsafe { gp::gp_file_new(&mut raw) }).map(|_| GpFile(raw))
    }

    fn bytes(&self) -> Result<Vec<u8>, c_int> {
        let (mut data, mut len) = (ptr::null(), 0);
        // SAFETY: on success `data` points to `len` bytes that live as long as the file object.
        unsafe {
            ok(gp::gp_file_get_data_and_size(self.0, &mut data, &mut len))?;
            Ok(if data.is_null() { Vec::new() } else { slice::from_raw_parts(data.cast(), len as usize).to_vec() })
        }
    }
}

impl Drop for GpFile {
    fn drop(&mut self) {
        // SAFETY: this holds the only reference.
        unsafe { gp::gp_file_unref(self.0) };
    }
}

type ListCall = unsafe extern "C" fn(*mut gp::Camera, *const c_char, *mut gp::CameraList, *mut gp::GPContext) -> c_int;

impl GphotoCamera {
    /// "usb:008,011" is the device file /dev/bus/usb/008/011.
    fn find_node(&self) -> Option<PathBuf> {
        let (mut info, mut path) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: both results belong to the open camera and are copied before it changes.
        let path = unsafe {
            if !cfg!(target_os = "linux") {
                return None;
            }
            ok(gp::gp_camera_get_port_info(self.raw, &mut info)).ok()?;
            ok(gp::gp_port_info_get_path(info, &mut path)).ok()?;
            CStr::from_ptr(path).to_str().ok()?
        };
        Some(Path::new("/dev/bus/usb").join(path.strip_prefix("usb:")?.replace(',', "/")))
    }

    fn error(&self, code: c_int) -> CamError {
        let link = matches!(
            code,
            gp::GP_ERROR_IO
                | gp::GP_ERROR_IO_READ
                | gp::GP_ERROR_IO_WRITE
                | gp::GP_ERROR_IO_USB_FIND
                | gp::GP_ERROR_IO_USB_CLAIM
                | gp::GP_ERROR_IO_USB_CLEAR_HALT
                | gp::GP_ERROR_TIMEOUT
        );
        if link || !self.present() { CamError::Disconnected } else { CamError::Other(describe(code)) }
    }

    fn names(&self, call: ListCall, folder: &str) -> Result<Vec<String>, CamError> {
        let folder = c_string(folder)?;
        let mut list = ptr::null_mut();
        // SAFETY: the list is ours, the names in it are copied before it is freed.
        unsafe {
            ok(gp::gp_list_new(&mut list)).map_err(|e| self.error(e))?;
            let names = ok(call(self.raw, folder.as_ptr(), list, self.context)).map(|_| {
                let name = |i| {
                    let mut name = ptr::null();
                    ok(gp::gp_list_get_name(list, i, &mut name)).ok()?;
                    CStr::from_ptr(name).to_str().ok().map(str::to_owned)
                };
                (0..gp::gp_list_count(list)).filter_map(name).collect()
            });
            gp::gp_list_unref(list);
            names.map_err(|e| self.error(e))
        }
    }

    fn file_info(&self, folder: &str, name: &str) -> Result<RemoteFile, CamError> {
        let (c_folder, c_name) = (c_string(folder)?, c_string(name)?);
        // SAFETY: the struct is plain numbers and bytes, for which zero is valid.
        let info = unsafe {
            let mut info: gp::CameraFileInfo = std::mem::zeroed();
            let code =
                gp::gp_camera_file_get_info(self.raw, c_folder.as_ptr(), c_name.as_ptr(), &mut info, self.context);
            ok(code).map_err(|e| self.error(e))?;
            info.file
        };
        let has = |field: gp::CameraFileInfoFields| info.fields.0 & field.0 != 0;
        let dims =
            has(gp::CameraFileInfoFields::GP_FILE_INFO_WIDTH) && has(gp::CameraFileInfoFields::GP_FILE_INFO_HEIGHT);
        Ok(RemoteFile {
            folder: folder.to_owned(),
            name: name.to_owned(),
            size: if has(gp::CameraFileInfoFields::GP_FILE_INFO_SIZE) { info.size } else { 0 },
            mtime: if has(gp::CameraFileInfoFields::GP_FILE_INFO_MTIME) { info.mtime } else { 0 },
            dims: dims.then_some((info.width, info.height)),
        })
    }

    /// Asks for all of one of the things the camera keeps for `file`.
    fn get(&self, file: &RemoteFile, what: CameraFileType, into: &GpFile) -> Result<(), CamError> {
        let (folder, name) = (c_string(&file.folder)?, c_string(&file.name)?);
        // SAFETY: all pointers are valid for the call.
        let code =
            unsafe { gp::gp_camera_file_get(self.raw, folder.as_ptr(), name.as_ptr(), what, into.0, self.context) };
        ok(code).map(drop).map_err(|e| self.error(e))
    }

    fn small(&self, file: &RemoteFile, what: CameraFileType) -> Result<Vec<u8>, CamError> {
        let into = GpFile::in_memory().map_err(|e| self.error(e))?;
        self.get(file, what, &into)?;
        into.bytes().map_err(|e| self.error(e))
    }

    /// Hands `file` to `each` block by block.
    fn blocks(&self, file: &RemoteFile, mut each: impl FnMut(&[u8]) -> Result<(), CamError>) -> Result<(), CamError> {
        let (folder, name) = (c_string(&file.folder)?, c_string(&file.name)?);
        let mut block = vec![0u8; BLOCK];
        let mut at = 0;
        while at < file.size {
            let mut len = (file.size - at).min(BLOCK as u64);
            // SAFETY: the buffer has room for the `len` bytes asked for.
            let code = unsafe {
                gp::gp_camera_file_read(
                    self.raw,
                    folder.as_ptr(),
                    name.as_ptr(),
                    CameraFileType::GP_FILE_TYPE_NORMAL,
                    at,
                    block.as_mut_ptr().cast(),
                    &mut len,
                    self.context,
                )
            };
            ok(code).map_err(|e| self.error(e))?;
            if len == 0 {
                break;
            }
            each(&block[..len as usize])?;
            at += len;
        }
        Ok(())
    }

    /// For videos over 4 GB, which this protocol can't read in blocks. Can't stop early.
    fn whole(&self, file: &RemoteFile, out: File, control: &mut Control<'_>) -> Result<(), CamError> {
        struct Sink<'a, 'b> {
            out: File,
            done: u64,
            error: Option<std::io::Error>,
            control: &'a mut Control<'b>,
        }
        unsafe extern "C" fn write(sink: *mut c_void, data: *mut c_uchar, len: *mut u64) -> c_int {
            // SAFETY: `sink` is the one below, and `data` has `len` bytes.
            let (sink, data) = unsafe { (&mut *sink.cast::<Sink>(), slice::from_raw_parts(data, *len as usize)) };
            if let Err(e) = sink.out.write_all(data) {
                sink.error = Some(e);
                return gp::GP_ERROR_NO_SPACE;
            }
            sink.done += data.len() as u64;
            (sink.control.progress)(sink.done);
            gp::GP_OK
        }

        let mut sink = Sink { out, done: 0, error: None, control };
        let mut handler = gp::CameraFileHandler { size: None, read: None, write: Some(write) };
        let mut raw = ptr::null_mut();
        // SAFETY: `handler` and `sink` outlive `into`, the only one to use them.
        let code = unsafe { gp::gp_file_new_from_handler(&mut raw, &mut handler, (&raw mut sink).cast()) };
        let into = ok(code).map(|_| GpFile(raw)).map_err(|e| self.error(e))?;
        let result = self.get(file, CameraFileType::GP_FILE_TYPE_NORMAL, &into);
        drop(into);
        match (sink.error, result) {
            (Some(e), _) => Err(e.into()),
            (None, Ok(())) if sink.control.cancelled() => Err(CamError::Cancelled),
            (None, result) => result,
        }
    }
}

impl Backend for GphotoCamera {
    fn model(&self) -> String {
        // SAFETY: as in `file_info`; the model is a C string inside the struct.
        let name = unsafe {
            let mut abilities: gp::CameraAbilities = std::mem::zeroed();
            gp::gp_camera_get_abilities(self.raw, &mut abilities);
            CStr::from_ptr(abilities.model.as_ptr()).to_string_lossy().into_owned()
        };
        // libgphoto2 says "Fuji Fujifilm X100V".
        name.strip_prefix("Fuji ").map(str::to_owned).unwrap_or(name)
    }

    fn folder(&mut self, folder: &str) -> Result<(Vec<String>, Vec<String>), CamError> {
        let folders = self.names(gp::gp_camera_folder_list_folders, folder)?;
        Ok((folders, self.names(gp::gp_camera_folder_list_files, folder)?))
    }

    fn info(&mut self, folder: &str, name: &str) -> Result<RemoteFile, CamError> {
        self.file_info(folder, name)
    }

    fn thumbnail(&mut self, file: &RemoteFile) -> Result<Option<RawThumb>, CamError> {
        if file.kind() == Some(Kind::Video) {
            return Ok(None);
        }
        // One read gives both the orientation and, usually, the thumbnail itself.
        let block = match self.small(file, CameraFileType::GP_FILE_TYPE_EXIF) {
            Err(CamError::Disconnected) => return Err(CamError::Disconnected),
            block => block.unwrap_or_default(),
        };
        let exif = exif::parse(&block);
        let jpeg = match exif.thumbnail {
            Some(jpeg) => jpeg.to_vec(),
            None => self.small(file, CameraFileType::GP_FILE_TYPE_PREVIEW)?,
        };
        Ok(Some(RawThumb { jpeg, orientation: exif.orientation.unwrap_or(1) }))
    }

    fn read(&mut self, file: &RemoteFile) -> Result<Vec<u8>, CamError> {
        let mut all = Vec::with_capacity(file.size as usize);
        self.blocks(file, |block| {
            all.extend_from_slice(block);
            Ok(())
        })?;
        Ok(all)
    }

    fn download(&mut self, file: &RemoteFile, to: &Path, control: &mut Control<'_>) -> Result<(), CamError> {
        let mut out = File::create_new(to)?;
        if file.size > u32::MAX as u64 {
            return self.whole(file, out, control);
        }
        let mut done = 0;
        if control.cancelled() {
            return Err(CamError::Cancelled);
        }
        self.blocks(file, |block| {
            out.write_all(block)?;
            done += block.len() as u64;
            (control.progress)(done);
            if control.cancelled() { Err(CamError::Cancelled) } else { Ok(()) }
        })
    }

    fn present(&self) -> bool {
        if let Some(node) = &self.node {
            return node.exists();
        }
        // Elsewhere, a short question about the card tells.
        let (mut info, mut count) = (ptr::null_mut(), 0);
        // SAFETY: the result is allocated for us with `malloc`; freeing null is fine.
        unsafe {
            let code = gp::gp_camera_get_storageinfo(self.raw, &mut info, &mut count, self.context);
            libc::free(info.cast());
            code >= 0
        }
    }
}

/// Against the camera on the desk: `cargo test real_camera -- --ignored --nocapture`.
#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use super::*;
    use crate::camera::fake::TempDir;
    use crate::model::pair;
    use crate::thumb;

    fn control<'a>(cancel: &'a AtomicBool, progress: &'a mut dyn FnMut(u64)) -> Control<'a> {
        Control { cancel, progress }
    }

    #[test]
    #[ignore = "needs a camera"]
    fn real_camera() {
        let dir = TempDir::new();
        let mut camera = GphotoConnector.connect().unwrap().expect("a camera is plugged in");
        let start = Instant::now();
        let files = list(&mut *camera);
        let shots = pair(files.clone());
        let raw_only: Vec<_> = shots.iter().filter(|s| s.jpeg.is_none() && s.raw.is_some()).collect();
        println!(
            "{}: {} files, {} shots, {} RAW only, listed in {:?}",
            camera.model(),
            files.len(),
            shots.len(),
            raw_only.len(),
            start.elapsed()
        );

        for shot in shots.iter().take(12).chain(raw_only.into_iter().take(3)) {
            let Some(cover) = shot.cover() else { continue };
            let t = camera.thumbnail(cover).unwrap().unwrap();
            let p = thumb::decode(&t, cover.dims).expect("a thumbnail that decodes");
            println!("{} {:?} orientation {} -> {}x{}", cover.name, cover.dims, t.orientation, p.width, p.height);
        }

        // A RAW+JPEG pair and a video, byte for byte the same whether read to memory or to disk.
        let pair = shots.iter().rev().find(|s| s.jpeg.is_some() && s.raw.is_some()).unwrap();
        let never = AtomicBool::new(false);
        let short = shots.iter().filter_map(|s| s.video.as_ref()).min_by_key(|v| v.size).unwrap();
        for file in [&pair.jpeg, &pair.raw].into_iter().flatten().chain([short]) {
            let to = dir.join(&file.name);
            let (start, mut steps) = (Instant::now(), 0);
            camera.download(file, &to, &mut control(&never, &mut |_| steps += 1)).unwrap();
            let disk = fs::read(&to).unwrap();
            println!("{} {} bytes in {:?}, {steps} progress steps", file.name, disk.len(), start.elapsed());
            assert_eq!(disk.len() as u64, file.size);
            assert!(disk == camera.read(file).unwrap());
            if let Ok(out) = std::env::var("FUTSCHI_OUT") {
                fs::copy(&to, Path::new(&out).join(&file.name)).unwrap();
            }
        }
    }

    fn list(camera: &mut dyn Backend) -> Vec<RemoteFile> {
        let (mut todo, mut files) = (vec![String::from("/")], Vec::new());
        while let Some(folder) = todo.pop() {
            let start = Instant::now();
            let (folders, names) = camera.folder(&folder).unwrap();
            let named = start.elapsed();
            files.extend(names.iter().map(|n| camera.info(&folder, n).unwrap()));
            println!("{folder}: {} files, names in {named:?}, all in {:?}", names.len(), start.elapsed());
            todo.extend(folders.iter().map(|f| crate::model::join(&folder, f)));
        }
        files
    }

    /// The camera must be usable right after a download was stopped, wherever that was.
    #[test]
    #[ignore = "needs a camera"]
    fn real_camera_cancel() {
        let dir = TempDir::new();
        let mut camera = GphotoConnector.connect().unwrap().expect("a camera is plugged in");
        let shots = pair(list(&mut *camera));
        let video = shots.iter().filter_map(|s| s.video.as_ref()).max_by_key(|v| v.size).unwrap();
        let photos: Vec<_> = shots.iter().filter_map(|s| s.jpeg.as_ref()).take(2).collect();
        for limit in [0, 3_000_000, 20_000_000, 41_000_000] {
            let stop = AtomicBool::new(limit == 0);
            let mut progress = |n| stop.store(limit == 0 || n > limit, Ordering::Relaxed);
            let result = camera.download(video, &dir.join(format!("{limit}")), &mut control(&stop, &mut progress));
            println!("stop after {limit}: {result:?}");
            assert_eq!(result, Err(CamError::Cancelled));
            let start = Instant::now();
            assert!(camera.thumbnail(photos[0]).unwrap().is_some());
            assert_eq!(camera.read(photos[1]).unwrap().len() as u64, photos[1].size);
            println!("   the camera went on in {:?}", start.elapsed());
        }
    }

    /// The way around for huge videos, tried on a photo.
    #[test]
    #[ignore = "needs a camera"]
    fn real_camera_whole() {
        let dir = TempDir::new();
        let mut camera = GphotoConnector.connect().unwrap().expect("a camera is plugged in");
        let files = list(&mut *camera);
        let file = files.iter().find(|f| f.kind() == Some(Kind::Jpeg)).unwrap();
        let (to, never, mut seen) = (dir.join("whole"), AtomicBool::new(false), 0);
        drop(camera);
        let mut raw = ptr::null_mut();
        // SAFETY: as in `connect`.
        let camera = unsafe {
            ok(gp::gp_camera_new(&mut raw)).unwrap();
            let camera = GphotoCamera { raw, context: gp::gp_context_new(), node: None };
            ok(gp::gp_camera_init(raw, camera.context)).unwrap();
            camera
        };
        let mut progress = |n| seen = n;
        camera.whole(file, File::create_new(&to).unwrap(), &mut control(&never, &mut progress)).unwrap();
        assert_eq!(fs::metadata(&to).unwrap().len(), file.size);
        assert!(seen == file.size && camera.present());
    }
}
