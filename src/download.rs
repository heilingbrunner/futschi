//! Writing files safely: complete or not at all, and never over something that is there.

use std::collections::HashMap;
use std::fs::{self, File, FileTimes};
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::camera::{Backend, CamError, Control};
use crate::lang::{Lang, Text};
use crate::model::RemoteFile;
use crate::platform::{free_space, rename_new};

/// Names and sizes of the files in a target directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetIndex(HashMap<String, u64>);

/// Where a camera file belongs in a target directory.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    /// It is there already, under this name.
    Present,
    Free(String),
}

impl TargetIndex {
    pub fn scan(dir: &Path) -> TargetIndex {
        let Ok(entries) = fs::read_dir(dir) else { return TargetIndex::default() };
        let files = entries.flatten().filter_map(|e| {
            let meta = fs::metadata(e.path()).ok().filter(|m| m.is_file())?;
            Some((e.file_name().into_string().ok()?, meta.len()))
        });
        TargetIndex(files.collect())
    }

    pub fn insert(&mut self, name: String, size: u64) {
        self.0.insert(name, size);
    }

    pub fn contains(&self, file: &RemoteFile) -> bool {
        self.place(file) == Place::Present
    }

    /// Walks `NAME.EXT`, `NAME-1.EXT`, ... to the same file or the first free name.
    fn place(&self, file: &RemoteFile) -> Place {
        let mut n = 0;
        loop {
            let name = numbered(&file.name, n);
            match self.0.get(&name) {
                Some(&size) if size == file.size => return Place::Present,
                Some(_) => n += 1,
                None => return Place::Free(name),
            }
        }
    }
}

fn numbered(name: &str, n: u32) -> String {
    match (n, name.rsplit_once('.')) {
        (0, _) => name.to_owned(),
        (n, Some((stem, ext))) => format!("{stem}-{n}.{ext}"),
        (n, None) => format!("{name}-{n}"),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    /// Written under this name.
    New(String),
    AlreadyThere,
}

/// Downloads `file` into `dir`: to a hidden part file first, renamed once it is complete.
pub fn save(
    camera: &mut dyn Backend,
    file: &RemoteFile,
    dir: &Path,
    index: &mut TargetIndex,
    control: &mut Control<'_>,
) -> Result<Saved, CamError> {
    if index.contains(file) {
        return Ok(Saved::AlreadyThere);
    }
    let part = dir.join(format!(".{}.futschi-part", file.name));
    let _ = fs::remove_file(&part);
    let result =
        camera.download(file, &part, control).and_then(|()| finish(file, dir, &part, index).map_err(CamError::Other));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map(Saved::New)
}

fn finish(file: &RemoteFile, dir: &Path, part: &Path, index: &mut TargetIndex) -> Result<String, Text> {
    let handle = File::options().write(true).open(part)?;
    let size = handle.metadata()?.len();
    if size != file.size {
        let expected = file.size;
        return Err(Text::new(
            format!("incomplete: got {size} of {expected} bytes"),
            format!("unvollständig: {size} von {expected} Bytes erhalten"),
        ));
    }
    if let Ok(secs) = u64::try_from(file.mtime) {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        // Some network and FAT mounts refuse this; the photo itself is fine.
        let _ = handle.set_times(FileTimes::new().set_modified(time));
    }
    handle.sync_all()?;
    loop {
        let name = match index.place(file) {
            Place::Free(name) => name,
            Place::Present => return Err(io::Error::from(io::ErrorKind::AlreadyExists).into()),
        };
        let target = dir.join(&name);
        match rename_new(part, &target) {
            Ok(()) => {
                index.insert(name.clone(), size);
                return Ok(name);
            }
            // Something appeared there since the scan: record it and try the next name.
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                index.insert(name, fs::metadata(&target).map_or(u64::MAX, |m| m.len()));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

/// Why nothing can be downloaded to `dir`, if so.
pub fn refuse(dir: &Path, needed: u64) -> Option<Text> {
    if !dir.is_dir() {
        let dir = dir.display();
        return Some(Text::new(
            format!("The folder {dir} does not exist."),
            format!("Den Ordner {dir} gibt es nicht."),
        ));
    }
    let free = free_space(dir)?;
    (needed > free).then(|| {
        let [en, de] = [Lang::En, Lang::De].map(|l| (l.bytes(needed), l.bytes(free)));
        Text::new(
            format!("Not enough space: {} needed, {} free.", en.0, en.1),
            format!("Zu wenig Platz: {} nötig, {} frei.", de.0, de.1),
        )
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::camera::fake::{FakeCamera, TempDir};
    use crate::model::file;

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    fn save_one(camera: &mut FakeCamera, f: &RemoteFile, dir: &Path, stop: &AtomicBool) -> Result<Saved, CamError> {
        let mut index = TargetIndex::scan(dir);
        save(camera, f, dir, &mut index, &mut Control { cancel: stop, progress: &mut |_| {} })
    }

    #[test]
    fn saves_with_capture_time_then_skips() {
        let (dir, stop) = (TempDir::new(), AtomicBool::new(false));
        let f = file("/1", "A.JPG", 1000, 1_598_270_400);
        let mut camera = FakeCamera::with(vec![f.clone()]);
        assert_eq!(save_one(&mut camera, &f, &dir, &stop), Ok(Saved::New("A.JPG".into())));
        let meta = fs::metadata(dir.join("A.JPG")).unwrap();
        assert_eq!(meta.len(), 1000);
        assert_eq!(meta.modified().unwrap(), SystemTime::UNIX_EPOCH + Duration::from_secs(1_598_270_400));
        assert_eq!(save_one(&mut camera, &f, &dir, &stop), Ok(Saved::AlreadyThere));
        assert_eq!(names(&dir), ["A.JPG"]);
    }

    #[test]
    fn a_different_photo_of_the_same_name_gets_a_number() {
        let (dir, stop) = (TempDir::new(), AtomicBool::new(false));
        fs::write(dir.join("A.JPG"), b"mine").unwrap();
        let f = file("/1", "A.JPG", 1000, 5);
        let mut camera = FakeCamera::with(vec![f.clone()]);
        assert_eq!(save_one(&mut camera, &f, &dir, &stop), Ok(Saved::New("A-1.JPG".into())));
        assert_eq!(fs::read(dir.join("A.JPG")).unwrap(), b"mine");
        assert_eq!(save_one(&mut camera, &f, &dir, &stop), Ok(Saved::AlreadyThere));
    }

    #[test]
    fn a_file_that_appears_after_the_scan_survives() {
        let (dir, stop) = (TempDir::new(), AtomicBool::new(false));
        let f = file("/1", "A.JPG", 1000, 5);
        let mut camera = FakeCamera::with(vec![f.clone()]);
        let mut index = TargetIndex::scan(&dir);
        fs::write(dir.join("A.JPG"), b"late").unwrap();
        let mut control = Control { cancel: &stop, progress: &mut |_| {} };
        let saved = save(&mut camera, &f, &dir, &mut index, &mut control);
        assert_eq!(saved, Ok(Saved::New("A-1.JPG".into())));
        assert_eq!(fs::read(dir.join("A.JPG")).unwrap(), b"late");
    }

    #[test]
    fn short_and_cancelled_transfers_leave_nothing() {
        let (dir, stop) = (TempDir::new(), AtomicBool::new(false));
        let f = file("/1", "A.JPG", 1000, 5);
        let mut camera = FakeCamera::with(vec![f.clone()]);
        camera.truncate = true;
        assert!(matches!(save_one(&mut camera, &f, &dir, &stop), Err(CamError::Other(_))));
        assert!(names(&dir).is_empty());
        camera.truncate = false;
        stop.store(true, Ordering::Relaxed);
        assert_eq!(save_one(&mut camera, &f, &dir, &stop), Err(CamError::Cancelled));
        assert!(names(&dir).is_empty());
    }

    #[test]
    fn refuses_missing_folders_and_full_disks() {
        let dir = TempDir::new();
        assert_eq!(refuse(&dir, 1), None);
        assert!(refuse(&dir, u64::MAX).unwrap().get(Lang::En).contains("Not enough space"));
        assert!(refuse(&dir.join("gone"), 1).unwrap().get(Lang::De).contains("gibt es nicht"));
    }
}
