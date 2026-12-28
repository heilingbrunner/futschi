//! Talking to a camera. PTP does one thing at a time, so [`worker`] owns the connection on its
//! own thread; everything else sends it commands and reads its events.

pub mod fake;
mod gp;
pub mod gphoto;
pub mod shelf;
pub mod worker;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::lang::Text;
use crate::model::RemoteFile;
use crate::thumb::RawThumb;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CamError {
    /// The camera is gone or stopped answering; reconnecting is the only way on.
    Disconnected,
    Cancelled,
    /// libgphoto2 is not installed; nothing goes without it.
    NoLibrary,
    Other(Text),
}

impl CamError {
    pub fn text(self) -> Text {
        match self {
            CamError::Disconnected => {
                Text::new("the camera was disconnected", "die Verbindung zur Kamera wurde getrennt")
            }
            CamError::Cancelled => Text::new("cancelled", "abgebrochen"),
            CamError::NoLibrary => Text::new("libgphoto2 is missing", "libgphoto2 fehlt"),
            CamError::Other(e) => e,
        }
    }
}

/// Files on the computer; the camera has its own errors.
impl From<std::io::Error> for CamError {
    fn from(e: std::io::Error) -> CamError {
        CamError::Other(e.into())
    }
}

/// How a running transfer is watched and stopped.
pub struct Control<'a> {
    pub cancel: &'a AtomicBool,
    /// Called now and then with the bytes written so far.
    pub progress: &'a mut dyn FnMut(u64),
}

impl Control<'_> {
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// An open camera. Read-only by design: there is no way to delete or upload through it.
pub trait Backend {
    fn model(&self) -> String;
    /// The folders and the names of the files in `folder`. The first time after an X100V was
    /// switched on this takes about 30 ms for each file; later it is quick.
    fn folder(&mut self, folder: &str) -> Result<(Vec<String>, Vec<String>), CamError>;
    fn info(&mut self, folder: &str, name: &str) -> Result<RemoteFile, CamError>;
    /// `None` when the camera has no thumbnail for this file, as for videos.
    fn thumbnail(&mut self, file: &RemoteFile) -> Result<Option<RawThumb>, CamError>;
    fn read(&mut self, file: &RemoteFile) -> Result<Vec<u8>, CamError>;
    /// Writes `file` to `to`, which must not exist yet.
    fn download(&mut self, file: &RemoteFile, to: &Path, control: &mut Control<'_>) -> Result<(), CamError>;
    /// Whether the camera is still plugged in.
    fn present(&self) -> bool;
}

pub trait Connector {
    /// `None` while there is no camera.
    fn connect(&mut self) -> Result<Option<Box<dyn Backend>>, CamError>;
}
