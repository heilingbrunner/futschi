//! What is on the card: files, the shots they form, and the days shots group into.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::platform::local_time;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Raw,
    Video,
}

/// One file on the camera.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFile {
    pub folder: String,
    pub name: String,
    pub size: u64,
    /// Capture time, seconds since the Unix epoch.
    pub mtime: i64,
    /// Sensor-side pixel size, before EXIF rotation.
    pub dims: Option<(u32, u32)>,
}

impl RemoteFile {
    pub fn kind(&self) -> Option<Kind> {
        let ext = self.name.rsplit_once('.')?.1.to_ascii_uppercase();
        match ext.as_str() {
            "JPG" | "JPEG" => Some(Kind::Jpeg),
            "RAF" => Some(Kind::Raw),
            "MOV" | "MP4" => Some(Kind::Video),
            _ => None,
        }
    }

    /// Unique on the card.
    pub fn path(&self) -> String {
        format!("{}/{}", self.folder, self.name)
    }

    /// Unique across cards, on which names repeat.
    pub fn id(&self) -> String {
        format!("{}:{}:{}", self.path(), self.size, self.mtime)
    }

    /// The camera doesn't give the size of a RAW; the sensor is 3:2.
    pub fn shape(&self) -> Option<(u32, u32)> {
        self.dims.or((self.kind() == Some(Kind::Raw)).then_some((3, 2)))
    }

    pub fn stem(&self) -> &str {
        self.name.rsplit_once('.').map_or(&self.name, |(s, _)| s)
    }
}

pub fn join(folder: &str, name: &str) -> String {
    format!("{}/{name}", folder.trim_end_matches('/'))
}

/// Which files of a RAW+JPEG pair to download.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Both,
    Jpeg,
    Raw,
}

/// One press of the shutter: a JPEG, a RAW, both, or a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    pub key: String,
    pub name: String,
    pub time: i64,
    pub jpeg: Option<Arc<RemoteFile>>,
    pub raw: Option<Arc<RemoteFile>>,
    pub video: Option<Arc<RemoteFile>>,
}

impl Shot {
    pub fn is_video(&self) -> bool {
        self.video.is_some()
    }

    /// The files `format` downloads. Videos are always included; a photo without the chosen
    /// format yields nothing.
    pub fn files(&self, format: Format) -> impl Iterator<Item = &Arc<RemoteFile>> {
        let jpeg = self.jpeg.as_ref().filter(|_| format != Format::Raw);
        let raw = self.raw.as_ref().filter(|_| format != Format::Jpeg);
        jpeg.into_iter().chain(raw).chain(self.video.as_ref())
    }

    /// The file that thumbnails and previews come from.
    pub fn cover(&self) -> Option<&Arc<RemoteFile>> {
        self.jpeg.as_ref().or(self.raw.as_ref())
    }
}

/// Pairs files by folder and name, newest shot first.
pub fn pair(files: Vec<RemoteFile>) -> Vec<Shot> {
    let mut shots: Vec<Shot> = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for file in files {
        let Some(kind) = file.kind() else { continue };
        let suffix = if kind == Kind::Video { ".video" } else { "" };
        // Rune reads a slash in an element's key as a path.
        let key = format!("{}/{}{suffix}", file.folder, file.stem()).replace('/', ":");
        let i = *by_key.entry(key.clone()).or_insert_with(|| {
            let name = file.stem().to_owned();
            shots.push(Shot { key, name, time: file.mtime, jpeg: None, raw: None, video: None });
            shots.len() - 1
        });
        let shot = &mut shots[i];
        shot.time = shot.time.min(file.mtime);
        let slot = match kind {
            Kind::Jpeg => &mut shot.jpeg,
            Kind::Raw => &mut shot.raw,
            Kind::Video => &mut shot.video,
        };
        *slot = Some(Arc::new(file));
    }
    shots.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.key.cmp(&a.key)));
    shots
}

/// A run of shots taken on one local calendar day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Day {
    pub date: Date,
    /// Indices into the shot list.
    pub shots: Vec<usize>,
}

/// Groups `shown` (indices into `shots`, already in display order) by local day.
pub fn by_day(shots: &[Shot], shown: impl IntoIterator<Item = usize>) -> Vec<Day> {
    let mut days: Vec<Day> = Vec::new();
    for i in shown {
        let date = Date::local(shots[i].time);
        match days.last_mut() {
            Some(d) if d.date == date => d.shots.push(i),
            _ => days.push(Day { date, shots: vec![i] }),
        }
    }
    days
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub weekday: u8,
}

impl Date {
    pub fn local(secs: i64) -> Date {
        let tm = local_time(secs);
        Date { year: tm.tm_year + 1900, month: tm.tm_mon as u8 + 1, day: tm.tm_mday as u8, weekday: tm.tm_wday as u8 }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let weekday = DAYS[self.weekday as usize % 7];
        let month = MONTHS[(self.month as usize).clamp(1, 12) - 1];
        write!(f, "{weekday}, {} {month} {}", self.day, self.year)
    }
}

/// `14:05` in local time.
pub fn clock(secs: i64) -> String {
    let tm = local_time(secs);
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

/// `12.1 MB`, in decimal units as file managers show them.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    match n {
        n if n >= 1e9 => format!("{:.1} GB", n / 1e9),
        n if n >= 1e6 => format!("{:.1} MB", n / 1e6),
        n => format!("{:.0} KB", (n / 1e3).ceil()),
    }
}

#[cfg(test)]
pub fn file(folder: &str, name: &str, size: u64, mtime: i64) -> RemoteFile {
    RemoteFile { folder: folder.into(), name: name.into(), size, mtime, dims: Some((6240, 4160)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_and_jpeg_pair_only_within_a_folder() {
        let shots = pair(vec![
            file("/100", "DSCF0001.JPG", 10, 100),
            file("/100", "DSCF0001.RAF", 50, 100),
            file("/101", "DSCF0001.JPG", 11, 200),
            file("/101", "DSCF0002.MOV", 99, 300),
            file("/101", "INDEX.DAT", 1, 300),
        ]);
        let names: Vec<_> = shots.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(names, [":101:DSCF0002.video", ":101:DSCF0001", ":100:DSCF0001"]);
        assert!(shots[2].jpeg.is_some() && shots[2].raw.is_some());
    }

    #[test]
    fn format_picks_files_and_videos_always_count() {
        let shots = pair(vec![
            file("/1", "A.JPG", 10, 3),
            file("/1", "A.RAF", 50, 3),
            file("/1", "B.JPG", 10, 2),
            file("/1", "C.MOV", 10, 1),
        ]);
        let count = |i: usize, f| shots[i].files(f).count();
        assert_eq!([count(0, Format::Both), count(0, Format::Jpeg), count(0, Format::Raw)], [2, 1, 1]);
        assert_eq!(count(1, Format::Raw), 0);
        assert_eq!(count(2, Format::Raw), 1);
    }

    #[test]
    fn days_split_at_local_midnight() {
        // Noon and the next noon are different days in every time zone.
        let noon = 1_598_270_400;
        let shots = pair(vec![
            file("/1", "A.JPG", 1, noon),
            file("/1", "B.JPG", 1, noon + 60),
            file("/1", "C.JPG", 1, noon + 86_400),
        ]);
        let days = by_day(&shots, 0..shots.len());
        assert_eq!(days.iter().map(|d| d.shots.clone()).collect::<Vec<_>>(), [vec![0], vec![1, 2]]);
    }
}
