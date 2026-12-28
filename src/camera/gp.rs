//! libgphoto2, which does the talking to cameras.
//!
//! On Linux it belongs to the system, on a Mac to Homebrew and on Windows to MSYS2, unless Futschi
//! brings it along, so it may not be there. Linked as usual, Futschi would then end before it could
//! say anything. So it is loaded at run time, and what Futschi uses of it is declared here.

#![allow(non_camel_case_types, reason = "the names are those in C")]

use std::ffi::{CStr, c_char, c_int, c_uchar, c_uint, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::platform;

static LIBRARY: OnceLock<Library> = OnceLock::new();

/// Where the library may be, in the version that the declarations are for.
fn places() -> Vec<PathBuf> {
    if cfg!(windows) {
        return vec!["libgphoto2-6.dll".into()];
    }
    if cfg!(not(target_os = "macos")) {
        return vec!["libgphoto2.so.6".into()];
    }
    const NAME: &str = "libgphoto2.6.dylib";
    if let Some(bundled) = platform::bundled_libraries() {
        // The drivers next to it only go with this one.
        return vec![bundled.join(NAME)];
    }
    // Homebrew for Apple and for Intel processors, MacPorts, and wherever macOS looks.
    let dirs = ["/opt/homebrew/opt/libgphoto2/lib", "/usr/local/opt/libgphoto2/lib", "/opt/local/lib", ""];
    dirs.map(|dir| Path::new(dir).join(NAME)).into()
}

/// Makes the functions usable; nothing else here may be called before this returned true.
/// After false it can be tried again: the library may have been installed meanwhile.
pub fn load() -> bool {
    if LIBRARY.get().is_some() {
        return true;
    }
    // Without its drivers, libgphoto2 would only ever say that there is no camera.
    if !platform::use_bundled_camera_drivers() {
        return false;
    }
    let found = places().iter().find_map(|place| {
        let mut parts = vec![platform::open_library(place)?];
        if cfg!(windows) {
            // Elsewhere, the functions of the libraries that it uses are found through it.
            parts.push(platform::open_library(Path::new("libgphoto2_port-12.dll"))?);
        }
        // SAFETY: these are libgphoto2's.
        unsafe { Library::find(&parts) }
    });
    found.map(|library| LIBRARY.get_or_init(|| library)).is_some()
}

macro_rules! functions {
    ($($name:ident($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        struct Library {
            $($name: unsafe extern "C" fn($($type),*) $(-> $result)?,)*
        }

        impl Library {
            /// # Safety
            /// `parts` must be libgphoto2 and what belongs to it.
            unsafe fn find(parts: &[platform::Opened]) -> Option<Library> {
                // SAFETY: the types are those in libgphoto2's headers.
                unsafe {
                    Some(Library {
                        $($name: {
                            let name = concat!(stringify!($name), "\0").as_bytes();
                            let name = CStr::from_bytes_with_nul(name).ok()?;
                            let found = parts.iter().find_map(|part| part.function(name))?;
                            std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($type),*) $(-> $result)?>(found)
                        },)*
                    })
                }
            }
        }

        $(
            pub unsafe extern "C" fn $name($($arg: $type),*) $(-> $result)? {
                let library = LIBRARY.get().expect("libgphoto2 is loaded");
                // SAFETY: up to the caller, as for the function itself.
                unsafe { (library.$name)($($arg),*) }
            }
        )*
    };
}

functions! {
    gp_camera_exit(camera: *mut Camera, context: *mut GPContext) -> c_int;
    gp_camera_file_get(camera: *mut Camera, folder: *const c_char, name: *const c_char, what: CameraFileType, into: *mut CameraFile, context: *mut GPContext) -> c_int;
    gp_camera_file_get_info(camera: *mut Camera, folder: *const c_char, name: *const c_char, info: *mut CameraFileInfo, context: *mut GPContext) -> c_int;
    gp_camera_file_read(camera: *mut Camera, folder: *const c_char, name: *const c_char, what: CameraFileType, offset: u64, into: *mut c_char, size: *mut u64, context: *mut GPContext) -> c_int;
    gp_camera_folder_list_files(camera: *mut Camera, folder: *const c_char, list: *mut CameraList, context: *mut GPContext) -> c_int;
    gp_camera_folder_list_folders(camera: *mut Camera, folder: *const c_char, list: *mut CameraList, context: *mut GPContext) -> c_int;
    gp_camera_get_abilities(camera: *mut Camera, abilities: *mut CameraAbilities) -> c_int;
    gp_camera_get_port_info(camera: *mut Camera, info: *mut GPPortInfo) -> c_int;
    gp_camera_get_storageinfo(camera: *mut Camera, info: *mut *mut CameraStorageInformation, count: *mut c_int, context: *mut GPContext) -> c_int;
    gp_camera_init(camera: *mut Camera, context: *mut GPContext) -> c_int;
    gp_camera_new(camera: *mut *mut Camera) -> c_int;
    gp_camera_unref(camera: *mut Camera) -> c_int;
    gp_context_new() -> *mut GPContext;
    gp_context_unref(context: *mut GPContext);
    gp_file_get_data_and_size(file: *mut CameraFile, data: *mut *const c_char, size: *mut c_ulong) -> c_int;
    gp_file_new(file: *mut *mut CameraFile) -> c_int;
    gp_file_new_from_handler(file: *mut *mut CameraFile, handler: *mut CameraFileHandler, data: *mut c_void) -> c_int;
    gp_file_unref(file: *mut CameraFile) -> c_int;
    gp_list_count(list: *mut CameraList) -> c_int;
    gp_list_get_name(list: *mut CameraList, index: c_int, name: *mut *const c_char) -> c_int;
    gp_list_new(list: *mut *mut CameraList) -> c_int;
    gp_list_unref(list: *mut CameraList) -> c_int;
    gp_port_info_get_path(info: GPPortInfo, path: *mut *mut c_char) -> c_int;
    gp_result_as_string(code: c_int) -> *const c_char;
}

/// Things that only libgphoto2 looks into.
macro_rules! opaque {
    ($($name:ident)*) => { $(#[repr(C)] pub struct $name { _inside: [u8; 0] })* };
}
opaque! { Camera CameraFile CameraList CameraStorageInformation GPContext PortInfo }
pub type GPPortInfo = *mut PortInfo;

#[repr(C)]
pub struct CameraAbilities {
    pub model: [c_char; 128],
    _status_and_port: [c_int; 2],
    _speed: [c_int; 64],
    _operations: [c_int; 3],
    _usb: [c_int; 5],
    _library_and_id: [[c_char; 1024]; 2],
    _device_type: c_int,
    _reserved: [c_int; 7],
}

#[repr(C)]
pub struct CameraFileInfo {
    _preview: Preview,
    pub file: CameraFileInfoFile,
    _audio: Audio,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CameraFileInfoFile {
    pub fields: CameraFileInfoFields,
    _status: c_int,
    pub size: u64,
    _type: [c_char; 64],
    pub width: u32,
    pub height: u32,
    _permissions: c_uint,
    pub mtime: libc::time_t,
}

#[repr(C)]
struct Preview {
    _fields_and_status: [c_int; 2],
    _size: u64,
    _type: [c_char; 64],
    _width_and_height: [u32; 2],
}

#[repr(C)]
struct Audio {
    _fields_and_status: [c_int; 2],
    _size: u64,
    _type: [c_char; 64],
}

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct CameraFileInfoFields(pub c_uint);

impl CameraFileInfoFields {
    pub const GP_FILE_INFO_SIZE: Self = Self(4);
    pub const GP_FILE_INFO_WIDTH: Self = Self(8);
    pub const GP_FILE_INFO_HEIGHT: Self = Self(16);
    pub const GP_FILE_INFO_MTIME: Self = Self(128);
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum CameraFileType {
    GP_FILE_TYPE_PREVIEW = 0,
    GP_FILE_TYPE_NORMAL = 1,
    GP_FILE_TYPE_EXIF = 4,
}

#[repr(C)]
pub struct CameraFileHandler {
    pub size: Option<unsafe extern "C" fn(*mut c_void, *mut u64) -> c_int>,
    pub read: Option<unsafe extern "C" fn(*mut c_void, *mut c_uchar, *mut u64) -> c_int>,
    pub write: Option<unsafe extern "C" fn(*mut c_void, *mut c_uchar, *mut u64) -> c_int>,
}

macro_rules! codes {
    ($($name:ident = $code:literal;)*) => {
        $(pub const $name: c_int = $code;)*

        #[cfg(test)]
        const CODES: &[(c_int, i64)] = &[$(($name, gphoto2::libgphoto2_sys::$name as i64)),*];
    };
}

codes! {
    GP_OK = 0;
    GP_ERROR = -1;
    GP_ERROR_NO_MEMORY = -3;
    GP_ERROR_LIBRARY = -4;
    GP_ERROR_NOT_SUPPORTED = -6;
    GP_ERROR_IO = -7;
    GP_ERROR_TIMEOUT = -10;
    GP_ERROR_IO_INIT = -31;
    GP_ERROR_IO_READ = -34;
    GP_ERROR_IO_WRITE = -35;
    GP_ERROR_IO_USB_CLEAR_HALT = -51;
    GP_ERROR_IO_USB_FIND = -52;
    GP_ERROR_IO_USB_CLAIM = -53;
    GP_ERROR_IO_LOCK = -60;
    GP_ERROR_CORRUPTED_DATA = -102;
    GP_ERROR_MODEL_NOT_FOUND = -105;
    GP_ERROR_DIRECTORY_NOT_FOUND = -107;
    GP_ERROR_FILE_NOT_FOUND = -108;
    GP_ERROR_CAMERA_BUSY = -110;
    GP_ERROR_CAMERA_ERROR = -113;
    GP_ERROR_NO_SPACE = -115;
}

/// The `gphoto2` crate makes its declarations from the headers of the installed libgphoto2.
#[cfg(test)]
mod tests {
    use std::mem::{align_of, offset_of, size_of};

    use gphoto2::libgphoto2_sys as sys;

    use super::*;

    #[test]
    fn finds_every_function() {
        assert!(load() && load());
        // SAFETY: returns a static string for any number.
        let text = unsafe { CStr::from_ptr(gp_result_as_string(GP_ERROR_TIMEOUT)) };
        assert!(!text.is_empty());
    }

    #[test]
    fn the_declarations_match_the_headers() {
        macro_rules! same {
            ($type:ident $($field:ident)*) => {
                assert_eq!(
                    [size_of::<$type>(), align_of::<$type>() $(, offset_of!($type, $field))*],
                    [size_of::<sys::$type>(), align_of::<sys::$type>() $(, offset_of!(sys::$type, $field))*],
                    stringify!($type)
                );
            };
        }
        same!(CameraAbilities model);
        same!(CameraFileInfo file);
        same!(CameraFileInfoFile fields size width height mtime);
        same!(CameraFileHandler size read write);
        same!(CameraFileType);
        for (ours, theirs) in CODES {
            assert_eq!(*ours as i64, *theirs);
        }
        let fields = |f: sys::CameraFileInfoFields| f.0;
        assert_eq!(CameraFileInfoFields::GP_FILE_INFO_SIZE.0, fields(sys::CameraFileInfoFields::GP_FILE_INFO_SIZE));
        assert_eq!(CameraFileInfoFields::GP_FILE_INFO_WIDTH.0, fields(sys::CameraFileInfoFields::GP_FILE_INFO_WIDTH));
        assert_eq!(CameraFileInfoFields::GP_FILE_INFO_HEIGHT.0, fields(sys::CameraFileInfoFields::GP_FILE_INFO_HEIGHT));
        assert_eq!(CameraFileInfoFields::GP_FILE_INFO_MTIME.0, fields(sys::CameraFileInfoFields::GP_FILE_INFO_MTIME));
        assert_eq!(CameraFileType::GP_FILE_TYPE_PREVIEW as u32, sys::CameraFileType::GP_FILE_TYPE_PREVIEW as u32);
        assert_eq!(CameraFileType::GP_FILE_TYPE_NORMAL as u32, sys::CameraFileType::GP_FILE_TYPE_NORMAL as u32);
        assert_eq!(CameraFileType::GP_FILE_TYPE_EXIF as u32, sys::CameraFileType::GP_FILE_TYPE_EXIF as u32);
    }
}
