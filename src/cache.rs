//! Thumbnails and the list of files kept on disk, so a card opens at once the next time.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::RemoteFile;
use crate::thumb::RawThumb;

/// What was on the card when it was last read.
#[derive(Serialize, Deserialize)]
struct Listing {
    model: String,
    files: Vec<RemoteFile>,
}

#[derive(Clone)]
pub struct ThumbCache {
    /// `None` keeps nothing.
    dir: Option<PathBuf>,
}

impl ThumbCache {
    pub fn new(dir: Option<PathBuf>) -> ThumbCache {
        let dir = dir.filter(|d| fs::create_dir_all(d).is_ok());
        ThumbCache { dir }
    }

    fn path(&self, file: &RemoteFile) -> Option<PathBuf> {
        let folder = file.folder.rsplit('/').next().unwrap_or_default();
        let name = format!("{folder}_{}_{}_{}.thumb", file.name, file.size, file.mtime);
        Some(self.dir.as_ref()?.join(name.replace('/', "_")))
    }

    pub fn get(&self, file: &RemoteFile) -> Option<RawThumb> {
        let mut jpeg = fs::read(self.path(file)?).ok()?;
        let orientation = jpeg.pop().filter(|o| (1..=8).contains(o))?;
        jpeg.starts_with(&[0xff, 0xd8]).then_some(RawThumb { jpeg, orientation })
    }

    /// Best effort: a full disk only means asking the camera again.
    pub fn put(&self, file: &RemoteFile, thumb: &RawThumb) {
        let Some(path) = self.path(file) else { return };
        replace(&path, &[&thumb.jpeg[..], &[thumb.orientation]].concat());
    }

    fn listing_path(&self) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.with_file_name("card.json"))
    }

    /// The files last seen on a camera of this `model`; empty when unknown.
    pub fn listing(&self, model: &str) -> Vec<RemoteFile> {
        let read = || serde_json::from_slice::<Listing>(&fs::read(self.listing_path()?).ok()?).ok();
        read().filter(|l| l.model == model).map(|l| l.files).unwrap_or_default()
    }

    pub fn put_listing(&self, model: &str, files: &[RemoteFile]) {
        let Some(path) = self.listing_path() else { return };
        if let Ok(data) = serde_json::to_vec(&Listing { model: model.into(), files: files.to_vec() }) {
            replace(&path, &data);
        }
    }

    pub fn clear_listing(&self) {
        if let Some(path) = self.listing_path() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Never leaves half a file under the real name.
fn replace(path: &Path, data: &[u8]) {
    let temp = path.with_extension("new");
    if fs::write(&temp, data).is_ok() {
        let _ = fs::rename(temp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::fake::TempDir;
    use crate::model::file;

    #[test]
    fn remembers_by_name_size_and_time() {
        let dir = TempDir::new();
        let cache = ThumbCache::new(Some(dir.join("thumbs")));
        let thumb = RawThumb { jpeg: vec![0xff, 0xd8, 5], orientation: 8 };
        let f = file("/store/DCIM/100_FUJI", "A.JPG", 10, 20);
        assert_eq!(cache.get(&f), None);
        cache.put(&f, &thumb);
        assert_eq!(cache.get(&f), Some(thumb));
        assert_eq!(cache.get(&file("/store/DCIM/101_FUJI", "A.JPG", 10, 20)), None);
        assert_eq!(cache.get(&file("/store/DCIM/100_FUJI", "A.JPG", 11, 20)), None);
    }

    #[test]
    fn remembers_the_card_of_a_camera() {
        let dir = TempDir::new();
        let cache = ThumbCache::new(Some(dir.join("thumbs")));
        let files = vec![file("/1", "A.JPG", 10, 20)];
        assert!(cache.listing("X100V").is_empty());
        cache.put_listing("X100V", &files);
        assert_eq!(cache.listing("X100V"), files);
        assert!(cache.listing("X-T5").is_empty());
        fs::write(dir.join("card.json"), b"{ nope").unwrap();
        assert!(cache.listing("X100V").is_empty());
    }

    #[test]
    fn clearing_the_listing_keeps_thumbnails() {
        let dir = TempDir::new();
        let cache = ThumbCache::new(Some(dir.join("thumbs")));
        let photo = file("/1", "A.JPG", 10, 20);
        let thumb = RawThumb { jpeg: vec![0xff, 0xd8, 5], orientation: 8 };
        cache.put(&photo, &thumb);
        cache.put_listing("X100V", std::slice::from_ref(&photo));

        cache.clear_listing();

        assert!(cache.listing("X100V").is_empty());
        assert_eq!(cache.get(&photo), Some(thumb));
        assert!(!dir.join("card.json").exists());
    }
}
