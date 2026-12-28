//! What differs between Linux, macOS and Windows.

use std::path::{Path, PathBuf};
use std::{fs, io};

const APP: &str = "futschi";

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

/// Where settings go.
pub fn config_dir() -> PathBuf {
    base(["XDG_CONFIG_HOME", "APPDATA"], [".config", "Library/Application Support", "AppData/Roaming"])
}

/// Where files go that can be made again.
pub fn cache_dir() -> PathBuf {
    base(["XDG_CACHE_HOME", "LOCALAPPDATA"], [".cache", "Library/Caches", "AppData/Local"])
}

/// The directory in a variable (Linux, Windows), or its default (Linux, macOS, Windows).
fn base([linux, windows]: [&str; 2], [on_linux, on_macos, on_windows]: [&str; 3]) -> PathBuf {
    let (var, default) = if cfg!(windows) {
        (Some(windows), on_windows)
    } else if cfg!(target_os = "macos") {
        (None, on_macos)
    } else {
        (Some(linux), on_linux)
    };
    let set = var.and_then(std::env::var_os).map(PathBuf::from).filter(|p| p.is_absolute());
    set.unwrap_or_else(|| home().join(default)).join(APP)
}

/// The Pictures folder; its name is localized on Linux.
pub fn pictures_dir() -> PathBuf {
    let home = home();
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let dirs = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    let named = dirs.lines().find_map(|l| l.strip_prefix("XDG_PICTURES_DIR=\"")?.strip_suffix('"'));
    let named = named.map(|p| match p.strip_prefix("$HOME/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(p),
    });
    named.into_iter().chain([home.join("Pictures")]).find(|p| p.is_dir()).unwrap_or(home)
}

/// `dir` with the home directory as `~`.
pub fn short(dir: &Path) -> String {
    let home = home();
    match dir.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) if home.is_absolute() => Path::new("~").join(rest).display().to_string(),
        _ => dir.display().to_string(),
    }
}

/// Renames without ever replacing `to`.
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    match sys::rename_new(from, to) {
        // The file system can't do it atomically (some network mounts): check, then rename.
        Err(e) if sys::UNSUPPORTED.contains(&e.raw_os_error().unwrap_or(0)) => {
            if to.symlink_metadata().is_ok() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::rename(from, to)
        }
        done => done,
    }
}

pub use sys::{free_space, local_time, use_bundled_camera_drivers};

#[cfg(unix)]
mod sys {
    use std::ffi::CString;
    use std::io;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub const UNSUPPORTED: &[i32] = &[libc::EINVAL, libc::ENOSYS, libc::ENOTSUP];

    fn c(path: &Path) -> io::Result<CString> {
        CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)
    }

    pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
        let (f, t) = (c(from)?, c(to)?);
        // SAFETY: both pointers are NUL-terminated strings that outlive the call.
        #[cfg(target_os = "macos")]
        let done = unsafe { libc::renamex_np(f.as_ptr(), t.as_ptr(), libc::RENAME_EXCL) };
        // SAFETY: as above.
        #[cfg(not(target_os = "macos"))]
        let done =
            unsafe { libc::renameat2(libc::AT_FDCWD, f.as_ptr(), libc::AT_FDCWD, t.as_ptr(), libc::RENAME_NOREPLACE) };
        if done == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    /// Bytes that can still be written to `dir`.
    #[allow(clippy::unnecessary_cast, reason = "the types differ on macOS")]
    pub fn free_space(dir: &Path) -> Option<u64> {
        let path = c(dir).ok()?;
        // SAFETY: `path` is NUL-terminated, and `statvfs` is plain data the call only writes.
        unsafe {
            let mut stat: libc::statvfs = std::mem::zeroed();
            (libc::statvfs(path.as_ptr(), &mut stat) == 0).then(|| stat.f_bavail as u64 * stat.f_frsize as u64)
        }
    }

    pub fn local_time(secs: i64) -> libc::tm {
        // SAFETY: `tm` is plain data for which all-zero is valid, and the call only writes it.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&secs, &mut tm);
            tm
        }
    }

    /// Points libgphoto2 at the drivers in Futschi.app: it only knows where they were when it was
    /// built. Must run before anything uses it, and before there are other threads.
    pub fn use_bundled_camera_drivers() {
        // Outside a bundle, and on Linux, libgphoto2 is installed with its drivers.
        #[cfg(target_os = "macos")]
        if let Some(contents) = std::env::current_exe().ok().as_deref().and_then(|exe| exe.parent()?.parent()) {
            for (name, dir) in [("CAMLIBS", "Resources/camlibs"), ("IOLIBS", "Resources/iolibs")] {
                let dir = contents.join(dir);
                if dir.is_dir() {
                    // SAFETY: no other thread is running yet.
                    unsafe { std::env::set_var(name, dir) };
                }
            }
        }
    }
}

#[cfg(windows)]
mod sys {
    use std::ffi::{CString, c_char, c_int};
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::{fs, io, ptr};

    /// ERROR_INVALID_FUNCTION and ERROR_NOT_SUPPORTED.
    pub const UNSUPPORTED: &[i32] = &[1, 50];

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
        fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all_free: *mut u64) -> i32;
    }

    unsafe extern "C" {
        fn _putenv_s(name: *const c_char, value: *const c_char) -> c_int;
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
        let (f, t) = (wide(from), wide(to));
        // SAFETY: both are NUL-terminated. Without flags the call fails if `to` exists.
        if unsafe { MoveFileExW(f.as_ptr(), t.as_ptr(), 0) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    /// Bytes that can still be written to `dir`.
    pub fn free_space(dir: &Path) -> Option<u64> {
        let (path, mut free) = (wide(dir), 0);
        // SAFETY: `path` is NUL-terminated; unwanted results may be null.
        let done = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, ptr::null_mut(), ptr::null_mut()) };
        (done != 0).then_some(free)
    }

    pub fn local_time(secs: i64) -> libc::tm {
        // SAFETY: `tm` is plain data for which all-zero is valid, and the call only writes it.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_s(&mut tm, &secs);
            tm
        }
    }

    /// Points libgphoto2 at the drivers next to the program: it only knows where they were when
    /// it was built. Must run before anything uses it.
    pub fn use_bundled_camera_drivers() {
        let Some(lib) = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("lib"))) else { return };
        for (name, kind) in [(c"CAMLIBS", "libgphoto2"), (c"IOLIBS", "libgphoto2_port")] {
            // The drivers are in a folder named after the version.
            let Some(dir) = first_dir(&lib.join(kind)) else { continue };
            let Some(dir) = dir.to_str().and_then(|d| CString::new(d).ok()) else { continue };
            // SAFETY: both are NUL-terminated. The C library keeps its own copy of the
            // environment, which `std::env::set_var` doesn't reach.
            unsafe { _putenv_s(name.as_ptr(), dir.as_ptr()) };
        }
    }

    fn first_dir(dir: &Path) -> Option<PathBuf> {
        fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.is_dir())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::fake::TempDir;

    #[test]
    fn renaming_never_replaces() {
        let dir = TempDir::new();
        let (a, b, c) = (dir.join("a"), dir.join("b"), dir.join("c"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert_eq!(rename_new(&a, &b).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&b).unwrap(), b"b");
        rename_new(&a, &c).unwrap();
        assert_eq!(fs::read(&c).unwrap(), b"a");
    }
}
