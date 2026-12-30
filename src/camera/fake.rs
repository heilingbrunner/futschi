//! A camera made of a directory (`--fake <dir>`), or of nothing at all in tests.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use super::{Backend, CamError, Connector, Control};
use crate::exif;
use crate::lang::Text;
use crate::model::{Kind, RemoteFile};
use crate::thumb::RawThumb;

#[derive(Clone, Default)]
pub struct FakeCamera {
    files: Vec<RemoteFile>,
    /// Where contents come from; without one they are made up.
    dir: Option<PathBuf>,
    /// Pretend transfers take time.
    pub slow: bool,
    #[cfg(test)]
    pub slow_info: bool,
    /// End transfers early, as a camera with a loose cable might.
    pub truncate: bool,
    pub unplugged: Arc<AtomicBool>,
    /// While set, reading a folder doesn't get anywhere.
    pub stuck: Arc<AtomicBool>,
}

impl FakeCamera {
    #[cfg(test)]
    pub fn with(files: Vec<RemoteFile>) -> FakeCamera {
        FakeCamera { files, ..FakeCamera::default() }
    }

    pub fn from_dir(dir: &Path) -> FakeCamera {
        let mut files: Vec<_> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let meta = e.metadata().ok().filter(|m| m.is_file())?;
                let mtime = meta.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?;
                let mut file = RemoteFile {
                    folder: "/DCIM/100_FUJI".into(),
                    name: e.file_name().into_string().ok()?,
                    size: meta.len(),
                    mtime: mtime.as_secs() as i64,
                    dims: None,
                };
                if file.kind()? == Kind::Jpeg {
                    let info = rune_jpeg::decode_info(&fs::read(e.path()).ok()?, Default::default()).ok()?;
                    file.dims = Some((info.width, info.height));
                }
                Some(file)
            })
            .collect();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        FakeCamera { files, dir: Some(dir.to_owned()), slow: true, ..FakeCamera::default() }
    }

    fn content(&self, file: &RemoteFile) -> Result<Vec<u8>, CamError> {
        match &self.dir {
            Some(dir) => Ok(fs::read(dir.join(&file.name))?),
            None => Ok(vec![0xab; file.size as usize]),
        }
    }

    fn plugged(&self) -> Result<(), CamError> {
        if self.present() { Ok(()) } else { Err(CamError::Disconnected) }
    }
}

impl Backend for FakeCamera {
    fn model(&self) -> String {
        "Fujifilm X100V (simulated)".into()
    }

    fn folder(&mut self, folder: &str) -> Result<(Vec<String>, Vec<String>), CamError> {
        while self.stuck.load(Ordering::Relaxed) && self.present() {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.plugged()?;
        let inside = |f: &&RemoteFile| f.folder == folder;
        let names = self.files.iter().filter(inside).map(|f| f.name.clone()).collect();
        let below = |f: &RemoteFile| {
            let rest = f.folder.strip_prefix(folder.trim_end_matches('/'))?.strip_prefix('/')?;
            Some(rest.split('/').next()?.to_owned()).filter(|n| !n.is_empty())
        };
        let folders: std::collections::BTreeSet<_> = self.files.iter().filter_map(below).collect();
        Ok((folders.into_iter().collect(), names))
    }

    fn info(&mut self, folder: &str, name: &str) -> Result<RemoteFile, CamError> {
        #[cfg(test)]
        if self.slow_info {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.plugged()?;
        let file = self.files.iter().find(|f| f.folder == folder && f.name == name);
        file.cloned().ok_or_else(|| CamError::Other(Text::same("no such file")))
    }

    fn thumbnail(&mut self, file: &RemoteFile) -> Result<Option<RawThumb>, CamError> {
        self.plugged()?;
        if self.dir.is_none() || file.kind() == Some(Kind::Video) {
            return Ok(None);
        }
        let content = self.content(file)?;
        let jpeg = exif::raf_jpeg(&content).unwrap_or(&content);
        let exif = exif::parse(&jpeg[..jpeg.len().min(1 << 16)]);
        let orientation = exif.orientation.unwrap_or(1);
        Ok(Some(RawThumb { jpeg: exif.thumbnail.unwrap_or(jpeg).to_vec(), orientation }))
    }

    fn read(&mut self, file: &RemoteFile) -> Result<Vec<u8>, CamError> {
        self.plugged()?;
        self.content(file)
    }

    fn download(&mut self, file: &RemoteFile, to: &Path, control: &mut Control<'_>) -> Result<(), CamError> {
        let content = self.content(file)?;
        let content = if self.truncate { &content[..content.len() / 2] } else { &content[..] };
        let mut out = File::create_new(to)?;
        let mut done = 0;
        for chunk in content.chunks((content.len() / 10).max(1)) {
            self.plugged()?;
            if control.cancelled() {
                return Err(CamError::Cancelled);
            }
            out.write_all(chunk)?;
            done += chunk.len() as u64;
            (control.progress)(done);
            if self.slow {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        Ok(())
    }

    fn present(&self) -> bool {
        !self.unplugged.load(Ordering::Relaxed)
    }
}

/// Hands out copies of one fake camera whenever it is plugged in.
pub struct FakeConnector(pub FakeCamera);

impl Connector for FakeConnector {
    fn connect(&mut self) -> Result<Option<Box<dyn Backend>>, CamError> {
        Ok(self.0.present().then(|| Box::new(self.0.clone()) as Box<dyn Backend>))
    }
}

/// A directory that is removed when dropped.
#[cfg(test)]
pub struct TempDir(PathBuf);

#[cfg(test)]
impl TempDir {
    pub fn new() -> TempDir {
        use std::sync::atomic::AtomicU32;
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("futschi-test-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

#[cfg(test)]
impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
