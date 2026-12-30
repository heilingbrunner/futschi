//! Everything the window shows, and what happens to it.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use rune::{Key, KeyEvent, Pixels, PointerPress, Tx, Waker};
use rune_kit::ZoomPan;

use crate::camera::worker::{Batch, Command, End, Event, Worker};
use crate::download::{Saved, TargetIndex};
use crate::lang::{Lang, Text};
use crate::model::{self, Day, Format, RemoteFile, Shot};
use crate::platform::LibraryFrom;
use crate::settings::{DownloadOrder, FontSize, Language, Settings, SlideshowInterval, Theme};

/// Thumbnails kept in memory; beyond this the longest unseen go.
const MAX_THUMBS: usize = 4000;
/// Full-size pictures kept, each about 100 MB decoded.
const MAX_PREVIEWS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Searching,
    Trouble(Text),
    /// libgphoto2 is not installed.
    NoLibrary,
    Reading,
    Ready,
    /// Gone while its photos are still shown.
    Lost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    New,
    Photos,
    Videos,
}

impl Filter {
    pub const ALL: [Filter; 4] = [Filter::All, Filter::New, Filter::Photos, Filter::Videos];

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Filter::All => lang.pick("All", "Alle"),
            Filter::New => lang.pick("New", "Neue"),
            Filter::Photos => lang.pick("Photos", "Fotos"),
            Filter::Videos => "Videos",
        }
    }
}

pub struct Thumb {
    /// `None` when the camera has no picture for this file.
    pub pixels: Option<Pixels>,
    seen: u64,
}

pub struct Viewer {
    pub key: String,
    pub zoom: ZoomPan,
    pub error: Option<Text>,
}

pub struct PhotoMenu {
    pub key: String,
    pub point: PointerPress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slideshow {
    forward: bool,
    until: Option<Instant>,
}

#[derive(Debug, Default)]
pub struct Progress {
    pub files: usize,
    pub files_done: usize,
    pub bytes: u64,
    pub bytes_done: u64,
    pub current: Option<(String, u64)>,
    pub saved: usize,
    pub present: usize,
    pub failed: Vec<(String, Text)>,
    started: Option<Instant>,
    cancel: Arc<AtomicBool>,
}

impl Progress {
    pub fn total_done(&self) -> u64 {
        self.bytes_done + self.current.as_ref().map_or(0, |(_, n)| *n)
    }

    pub fn fraction(&self) -> f32 {
        if self.bytes == 0 { 0.0 } else { (self.total_done() as f64 / self.bytes as f64).min(1.0) as f32 }
    }

    /// Bytes per second so far, once there is something to measure.
    pub fn rate(&self) -> Option<f64> {
        let secs = self.started?.elapsed().as_secs_f64();
        (secs > 0.5 && self.total_done() > 0).then(|| self.total_done() as f64 / secs)
    }

    pub fn cancelling(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

pub enum Transfer {
    Idle,
    Running(Progress),
    Finished(Progress, End),
}

/// What pressing Download would do now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub shots: usize,
    pub files: usize,
    pub bytes: u64,
    /// Files that are in the target folder already.
    pub present: usize,
    /// Selected shots that lack the chosen format.
    pub lacking: usize,
}

/// A folder and what was found in it.
type Scan = (PathBuf, TargetIndex);

pub struct App {
    pub link: Link,
    pub model: String,
    pub shots: Vec<Shot>,
    pub filter: Filter,
    pub days: Vec<Day>,
    /// Changes whenever the grid's items do.
    pub version: u64,
    pub selected: HashSet<String>,
    /// Where a Shift+click range starts, and where the arrow keys are.
    pub cursor: Option<String>,
    pub downloaded: HashSet<String>,
    pub target: PathBuf,
    pub format: Format,
    pub theme: Theme,
    pub language: Language,
    pub font_size: FontSize,
    pub download_order: DownloadOrder,
    pub slideshow_interval: SlideshowInterval,
    /// What the desktop speaks.
    pub system: Lang,
    pub library_from: LibraryFrom,
    pub settings_open: bool,
    /// Where the manual is written before the browser opens it.
    pub help_dir: PathBuf,
    pub thumbs: HashMap<String, Thumb>,
    pub viewer: Option<Viewer>,
    pub photo_menu: Option<PhotoMenu>,
    pub slideshow: Option<Slideshow>,
    /// Takes zoom events that arrive after the viewer closed.
    pub idle_zoom: ZoomPan,
    pub previews: Vec<(String, rune::Image)>,
    pub transfer: Transfer,
    /// Columns in the grid, as last drawn.
    pub columns: Cell<usize>,
    pub notice: Option<Text>,
    settings: Option<PathBuf>,
    index: TargetIndex,
    visible: Vec<usize>,
    /// The grid items last reported to be on screen.
    window: std::ops::Range<usize>,
    /// How many of `previews` were ready at the last poll.
    decoded: usize,
    tick: u64,
    worker: Option<Worker>,
    images: Option<rune::ImageCache>,
    waker: Option<Waker>,
    scans: (Sender<Scan>, Receiver<Scan>),
}

impl App {
    /// `settings` is where choices are kept; `None` forgets them.
    pub fn new(settings: Option<PathBuf>) -> App {
        let saved = settings.as_deref().map(Settings::load).unwrap_or_default();
        App {
            link: Link::Searching,
            model: String::new(),
            shots: Vec::new(),
            filter: Filter::All,
            days: Vec::new(),
            version: 0,
            selected: HashSet::new(),
            cursor: None,
            downloaded: HashSet::new(),
            target: saved.target.unwrap_or_else(crate::platform::pictures_dir),
            format: saved.format,
            theme: saved.theme,
            language: saved.language,
            font_size: saved.font_size,
            download_order: saved.download_order,
            slideshow_interval: saved.slideshow_interval,
            system: Lang::default(),
            library_from: crate::platform::library_from(),
            settings_open: false,
            help_dir: crate::platform::cache_dir(),
            thumbs: HashMap::new(),
            viewer: None,
            photo_menu: None,
            slideshow: None,
            idle_zoom: ZoomPan::new(),
            previews: Vec::new(),
            transfer: Transfer::Idle,
            columns: Cell::new(1),
            notice: None,
            settings,
            index: TargetIndex::default(),
            visible: Vec::new(),
            window: 0..0,
            decoded: 0,
            tick: 0,
            worker: None,
            images: None,
            waker: None,
            scans: channel(),
        }
    }

    pub fn start(&mut self, worker: Worker, waker: Waker) {
        self.images = Some(rune::ImageCache::new(waker.clone()));
        self.worker = Some(worker);
        self.waker = Some(waker);
        self.scan();
    }

    /// Stops a running download, removes its part file and closes the camera.
    pub fn stop(&mut self) {
        drop(self.closing());
    }

    /// The same, for the caller to drop: that waits for the camera to finish what it is doing,
    /// which can take half a minute while it reads a card. Cutting it off can upset an X100V.
    pub fn closing(&mut self) -> Option<Worker> {
        self.cancel();
        self.worker.take()
    }

    fn send(&self, command: Command) {
        if let Some(worker) = &self.worker {
            let _ = worker.commands.send(command);
        }
    }

    // Events

    /// Takes in what the camera thread and folder scans sent. True when something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.worker.as_ref().and_then(|w| w.events.try_recv().ok()) {
            self.event(event);
            changed = true;
        }
        while let Ok((dir, index)) = self.scans.1.try_recv() {
            if dir == self.target {
                self.index = index;
                self.refresh();
                changed = true;
            }
        }
        // Decoding a full-size picture wakes the window but sends nothing.
        let decoded = self.previews.iter().filter(|(_, image)| image.is_ready()).count();
        changed |= std::mem::replace(&mut self.decoded, decoded) != decoded;
        changed |= self.tick_slideshow();
        changed
    }

    pub fn event(&mut self, event: Event) {
        match event {
            Event::Searching if self.link != Link::Lost => self.link = Link::Searching,
            Event::Searching => {}
            Event::Trouble(e) => self.link = Link::Trouble(e),
            Event::NoLibrary => self.link = Link::NoLibrary,
            Event::Connected(model) => {
                self.model = model;
                self.link = Link::Reading;
            }
            Event::Lost => self.link = Link::Lost,
            Event::Listed { files, done } => self.listed(files, done),
            Event::Thumb(file, picture) => {
                let pixels = picture.map(|p| Pixels::from_rgba(p.width, p.height, p.rgba));
                self.thumbs.insert(file.id(), Thumb { pixels, seen: self.tick });
                self.trim_thumbs();
            }
            Event::Preview(file, jpeg) => self.preview(&file, jpeg),
            Event::FileStarted(file) => {
                if let Transfer::Running(p) = &mut self.transfer {
                    p.started.get_or_insert_with(Instant::now);
                    p.current = Some((file.name.clone(), 0));
                }
            }
            Event::FileProgress(bytes) => {
                if let Transfer::Running(Progress { current: Some(c), .. }) = &mut self.transfer {
                    c.1 = bytes;
                }
            }
            Event::FileDone(file, result) => self.file_done(&file, result),
            Event::BatchDone(end) => self.batch_done(end),
            Event::CacheCleared(result) => {
                self.notice = Some(match result {
                    Ok(()) => Text::new("Thumbnail cache cleared", "Vorschaubild-Cache gelöscht"),
                    Err(e) => Text::because(
                        "The thumbnail cache could not be cleared",
                        "Der Vorschaubild-Cache konnte nicht gelöscht werden",
                        e,
                    ),
                });
            }
        }
    }

    /// Until `done`, some of `files` may only be remembered from last time.
    fn listed(&mut self, files: Vec<RemoteFile>, done: bool) {
        let old = std::mem::replace(&mut self.shots, model::pair(files));
        self.link = if done { Link::Ready } else { Link::Reading };
        let old: HashMap<&String, &Shot> = old.iter().map(|s| (&s.key, s)).collect();
        let keys: HashMap<&String, &Shot> = self.shots.iter().map(|s| (&s.key, s)).collect();
        // On another card, the same name is another photo.
        self.selected.retain(|k| match (old.get(k), keys.get(k)) {
            (Some(old), Some(new)) => old == new,
            (None, Some(_)) => true,
            (_, None) => !done,
        });
        let keys: HashSet<&String> = keys.into_keys().collect();
        if self.cursor.as_ref().is_some_and(|k| !keys.contains(k)) {
            self.cursor = None;
        }
        if self.viewer.as_ref().is_some_and(|v| !keys.contains(&v.key)) {
            self.viewer = None;
        }
        self.refresh();
        self.request_preview();
    }

    fn preview(&mut self, file: &RemoteFile, jpeg: Result<Vec<u8>, Text>) {
        let id = file.id();
        match (jpeg, &self.images) {
            (Ok(jpeg), Some(images)) => {
                let image = images.load(jpeg);
                self.previews.retain(|(p, _)| *p != id);
                self.previews.push((id, image));
                self.decoded = usize::MAX;
                if self.previews.len() > MAX_PREVIEWS {
                    self.previews.remove(0);
                }
            }
            (Err(e), _) => {
                if self.open_file().is_some_and(|f| f.id() == id)
                    && let Some(viewer) = &mut self.viewer
                {
                    viewer.error = Some(e);
                }
            }
            _ => {}
        }
    }

    fn file_done(&mut self, file: &RemoteFile, result: Result<Saved, Text>) {
        let Transfer::Running(p) = &mut self.transfer else { return };
        p.current = None;
        p.files_done += 1;
        p.bytes_done += file.size;
        match result {
            Ok(Saved::New(name)) => {
                p.saved += 1;
                self.index.insert(name, file.size);
            }
            Ok(Saved::AlreadyThere) => p.present += 1,
            Err(e) => p.failed.push((file.name.clone(), e)),
        }
    }

    fn batch_done(&mut self, end: End) {
        let Transfer::Running(mut p) = std::mem::replace(&mut self.transfer, Transfer::Idle) else { return };
        p.current = None;
        self.transfer = Transfer::Finished(p, end);
        self.refresh();
        let downloaded = &self.downloaded;
        self.selected.retain(|k| !downloaded.contains(k));
        self.scan();
    }

    // What is shown

    fn matches(&self, shot: &Shot) -> bool {
        match self.filter {
            Filter::All => true,
            Filter::New => self.is_new(shot),
            Filter::Photos => !shot.is_video(),
            Filter::Videos => shot.is_video(),
        }
    }

    /// Whether downloading `shot` now would bring something.
    fn is_new(&self, shot: &Shot) -> bool {
        !self.downloaded.contains(&shot.key) && shot.files(self.format).next().is_some()
    }

    pub fn new_count(&self) -> usize {
        self.shots.iter().filter(|s| self.is_new(s)).count()
    }

    /// Recomputes which shots are downloaded, and the grid from that.
    fn refresh(&mut self) {
        let downloaded = self.shots.iter().filter(|shot| {
            let mut files = shot.files(self.format).peekable();
            files.peek().is_some() && files.all(|f| self.index.contains(f))
        });
        self.downloaded = downloaded.map(|s| s.key.clone()).collect();
        self.regroup();
    }

    fn regroup(&mut self) {
        let shown = (0..self.shots.len()).filter(|&i| self.matches(&self.shots[i]));
        let days = model::by_day(&self.shots, shown);
        if days != self.days || self.version == 0 {
            self.days = days;
        }
        self.version += 1;
        // Other photos may be on screen now without any scrolling.
        self.visible.clear();
        self.scrolled(self.window.clone());
    }

    /// Positions in display order.
    pub fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        self.days.iter().flat_map(|d| d.shots.iter().copied())
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.shown().position(|i| self.shots[i].key == key)
    }

    pub fn thumb(&self, shot: &Shot) -> Option<&Thumb> {
        self.thumbs.get(&shot.cover()?.id())
    }

    /// The grid shows these of its items: each day is a header and then its shots.
    pub fn scrolled(&mut self, items: std::ops::Range<usize>) {
        self.window = items.clone();
        let mut visible = Vec::new();
        let mut at = 0;
        for day in &self.days {
            let tiles = at + 1..at + 1 + day.shots.len();
            let (from, to) = (items.start.max(tiles.start), items.end.min(tiles.end));
            if from < to {
                visible.extend_from_slice(&day.shots[from - tiles.start..to - tiles.start]);
            }
            at = tiles.end;
        }
        if visible == self.visible {
            return;
        }
        self.tick += 1;
        let mut wanted = Vec::new();
        for &i in &visible {
            let Some(cover) = self.shots[i].cover() else { continue };
            match self.thumbs.get_mut(&cover.id()) {
                Some(thumb) => thumb.seen = self.tick,
                None => wanted.push(cover.clone()),
            }
        }
        self.visible = visible;
        if let Some(worker) = &self.worker {
            worker.show(wanted);
        }
    }

    #[cfg(test)]
    pub fn on_screen(&self) -> &[usize] {
        &self.visible
    }

    fn trim_thumbs(&mut self) {
        if self.thumbs.len() <= MAX_THUMBS + MAX_THUMBS / 10 {
            return;
        }
        let mut seen: Vec<u64> = self.thumbs.values().map(|t| t.seen).collect();
        seen.sort_unstable();
        let oldest = seen[self.thumbs.len() - MAX_THUMBS];
        let tick = self.tick;
        self.thumbs.retain(|_, t| t.seen >= oldest || t.seen == tick);
    }

    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.regroup();
    }

    // Selection

    /// A click on a tile: toggles it, or with `range` selects everything from the last one.
    pub fn click(&mut self, key: &str, range: bool) {
        let from = self.cursor.as_deref().and_then(|c| self.position(c));
        match (range, from, self.position(key)) {
            (true, Some(a), Some(b)) => {
                let keys: Vec<_> =
                    self.shown().skip(a.min(b)).take(a.abs_diff(b) + 1).map(|i| self.shots[i].key.clone()).collect();
                self.selected.extend(keys);
            }
            _ => {
                if !self.selected.remove(key) {
                    self.selected.insert(key.to_owned());
                }
                self.cursor = Some(key.to_owned());
            }
        }
        self.dismiss();
    }

    /// Selects a whole day, or clears it when all of it is selected.
    pub fn toggle_day(&mut self, day: usize) {
        let Some(day) = self.days.get(day) else { return };
        let keys: Vec<_> = day.shots.iter().map(|&i| self.shots[i].key.clone()).collect();
        if keys.iter().all(|k| self.selected.contains(k)) {
            for key in &keys {
                self.selected.remove(key);
            }
        } else {
            self.selected.extend(keys);
        }
        self.dismiss();
    }

    pub fn select_all(&mut self) {
        let keys: Vec<_> = self.shown().map(|i| self.shots[i].key.clone()).collect();
        self.selected.extend(keys);
        self.dismiss();
    }

    pub fn select_new(&mut self) {
        self.selected = self.shots.iter().filter(|s| self.is_new(s)).map(|s| s.key.clone()).collect();
        self.dismiss();
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    /// Puts away the report of the last download.
    pub fn dismiss(&mut self) {
        if matches!(self.transfer, Transfer::Finished(..)) {
            self.transfer = Transfer::Idle;
        }
        self.notice = None;
    }

    // Downloading

    fn wanted(&self) -> impl Iterator<Item = &Shot> {
        self.shots.iter().filter(|s| self.selected.contains(&s.key))
    }

    pub fn plan(&self) -> Plan {
        let mut plan = Plan::default();
        for shot in self.wanted() {
            plan.shots += 1;
            let before = plan.files + plan.present;
            for file in shot.files(self.format) {
                if self.index.contains(file) {
                    plan.present += 1;
                } else {
                    plan.files += 1;
                    plan.bytes += file.size;
                }
            }
            plan.lacking += (plan.files + plan.present == before) as usize;
        }
        plan
    }

    pub fn can_download(&self) -> bool {
        self.link == Link::Ready && !matches!(self.transfer, Transfer::Running(_)) && self.plan().files > 0
    }

    pub fn download(&mut self) {
        if !self.can_download() {
            return;
        }
        let mut shots: Vec<_> = self.wanted().collect();
        if self.download_order == DownloadOrder::Oldest {
            shots.reverse();
        }
        let files: Vec<_> =
            shots.into_iter().flat_map(|s| s.files(self.format)).filter(|f| !self.index.contains(f)).cloned().collect();
        let progress =
            Progress { files: files.len(), bytes: files.iter().map(|f| f.size).sum(), ..Progress::default() };
        let cancel = progress.cancel.clone();
        self.transfer = Transfer::Running(progress);
        self.send(Command::Download(Batch { files, dir: self.target.clone(), cancel }));
    }

    pub fn cancel(&mut self) {
        if let Transfer::Running(p) = &self.transfer {
            p.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn set_format(&mut self, format: Format) {
        self.format = format;
        self.dismiss();
        self.refresh();
        self.save_settings();
    }

    pub fn set_target(&mut self, dir: PathBuf) {
        self.target = dir;
        self.index = TargetIndex::default();
        self.dismiss();
        self.refresh();
        self.scan();
        self.save_settings();
    }

    pub fn set_theme(&mut self, theme: Theme, tx: &mut Tx) {
        self.theme = theme;
        tx.set_color_scheme(theme.scheme());
        self.save_settings();
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
        self.save_settings();
    }

    pub fn set_font_size(&mut self, size: FontSize) {
        self.font_size = size;
        self.save_settings();
    }

    pub fn set_download_order(&mut self, order: DownloadOrder) {
        self.download_order = order;
        self.save_settings();
    }

    pub fn set_slideshow_interval(&mut self, interval: SlideshowInterval) {
        self.slideshow_interval = interval;
        self.save_settings();
    }

    pub fn clear_cache(&self) {
        self.send(Command::ClearCache);
    }

    /// The language to show.
    pub fn lang(&self) -> Lang {
        self.language.lang(self.system)
    }

    /// Opens the manual in the browser.
    pub fn help(&mut self, tx: &mut Tx) {
        match crate::help::write(&self.help_dir, self.theme, self.lang()) {
            Ok(page) => self.launch(page, tx),
            Err(e) => self.not_opened(&self.help_dir.clone(), e.into()),
        }
    }

    /// Opens a file or folder in the program that the desktop has for it.
    pub fn launch(&mut self, path: PathBuf, tx: &mut Tx) {
        let opened = if cfg!(target_os = "linux") {
            // `open_path` goes through the desktop's "Open with" dialog, and a browser from Flatpak
            // doesn't get to see a file chosen there.
            let opening = path.clone();
            tx.open_paths_with_then("xdg-open", [&path], move |s: &mut App, done, _| {
                if let Err(e) = done {
                    s.not_opened(&opening, e.into());
                }
            })
        } else {
            tx.open_path(&path)
        };
        if let Err(e) = opened {
            self.not_opened(&path, e.into());
        }
    }

    fn not_opened(&mut self, path: &Path, reason: Text) {
        self.dismiss();
        let path = crate::platform::short(path);
        let (en, de) = (format!("{path} could not be opened"), format!("{path} kann nicht geöffnet werden"));
        self.notice = Some(Text::because(&en, &de, reason));
    }

    fn save_settings(&mut self) {
        let Some(path) = &self.settings else { return };
        let settings = Settings {
            target: Some(self.target.clone()),
            format: self.format,
            theme: self.theme,
            language: self.language,
            font_size: self.font_size,
            download_order: self.download_order,
            slideshow_interval: self.slideshow_interval,
        };
        if let Err(e) = settings.save(path) {
            self.notice = Some(Text::because(
                "Your choice could not be saved",
                "Die Einstellung kann nicht gespeichert werden",
                e,
            ));
        }
    }

    /// Looks through the target folder off the UI thread: it may be on a slow disk.
    pub fn scan(&self) {
        let Some(waker) = self.waker.clone() else { return };
        let (dir, results) = (self.target.clone(), self.scans.0.clone());
        std::thread::spawn(move || {
            let index = TargetIndex::scan(&dir);
            let _ = results.send((dir, index));
            waker();
        });
    }

    // Viewer

    pub fn open(&mut self, key: &str) {
        self.cursor = Some(key.to_owned());
        self.viewer = Some(Viewer { key: key.to_owned(), zoom: ZoomPan::new(), error: None });
        self.request_preview();
    }

    pub fn show_photo_menu(&mut self, key: &str, point: PointerPress) {
        self.photo_menu = self
            .shots
            .iter()
            .any(|shot| shot.key == key && !shot.is_video())
            .then(|| PhotoMenu { key: key.to_owned(), point });
    }

    pub fn start_slideshow(&mut self, forward: bool) {
        let Some(menu) = self.photo_menu.take() else { return };
        self.open(&menu.key);
        self.slideshow = Some(Slideshow { forward, until: None });
    }

    pub fn stop_slideshow(&mut self) {
        self.slideshow = None;
    }

    fn tick_slideshow(&mut self) -> bool {
        let Some(slideshow) = self.slideshow else { return false };
        if self.viewer.is_none() {
            self.slideshow = None;
            return true;
        }
        if self.full_size().is_none() {
            return false;
        }
        if let Some(until) = slideshow.until {
            if until > Instant::now() {
                return false;
            }
            let key = self.next_photo(slideshow.forward);
            if let Some(key) = key {
                self.open(&key);
                if let Some(slideshow) = &mut self.slideshow {
                    slideshow.until = None;
                }
            } else {
                self.slideshow = None;
            }
            return true;
        }
        let delay = Duration::from_secs(self.slideshow_interval.seconds());
        let until = Instant::now() + delay;
        if let Some(slideshow) = &mut self.slideshow {
            slideshow.until = Some(until);
        }
        if let Some(waker) = &self.waker {
            let waker = waker.clone();
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                waker();
            });
        }
        false
    }

    pub fn viewed(&self) -> Option<&Shot> {
        let key = &self.viewer.as_ref()?.key;
        self.shots.iter().find(|s| s.key == *key)
    }

    fn open_file(&self) -> Option<Arc<RemoteFile>> {
        self.viewed()?.cover().cloned()
    }

    /// The full-size picture of the open shot, once it is decoded.
    pub fn full_size(&self) -> Option<&rune::Image> {
        let id = self.open_file()?.id();
        self.previews.iter().find(|(p, _)| *p == id).map(|(_, image)| image).filter(|i| i.is_ready())
    }

    fn request_preview(&mut self) {
        let Some(file) = self.open_file() else { return };
        let id = file.id();
        if let Some(i) = self.previews.iter().position(|(p, _)| *p == id) {
            let kept = self.previews.remove(i);
            self.previews.push(kept);
        } else {
            self.send(Command::Preview(file));
        }
    }

    /// Where the open shot is among those shown: its number and how many there are.
    pub fn place(&self) -> Option<(usize, usize)> {
        Some((self.position(&self.viewer.as_ref()?.key)? + 1, self.shown().count()))
    }

    pub fn step(&mut self, forward: bool) {
        let Some((place, count)) = self.place() else { return };
        let next = if forward { place } else { place.wrapping_sub(2) };
        let key = self.shown().nth(next).filter(|_| next < count).map(|i| self.shots[i].key.clone());
        if let Some(key) = key {
            self.open(&key);
        }
    }

    fn next_photo(&self, forward: bool) -> Option<String> {
        let (place, count) = self.place()?;
        let mut at = if forward { place } else { place.wrapping_sub(2) };
        while at < count {
            let key = self.shown().nth(at)?;
            let shot = &self.shots[key];
            if !shot.is_video() {
                return Some(shot.key.clone());
            }
            at = if forward { at + 1 } else { at.wrapping_sub(1) };
        }
        None
    }

    #[cfg(test)]
    pub fn finish_slideshow_interval(&mut self) {
        if let Some(slideshow) = &mut self.slideshow {
            slideshow.until = Some(Instant::now());
        }
    }

    // Keys

    pub fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let command = |c: char| event.key == Key::Command(c);
        let space = event.key == Key::Text(" ".into());
        if event.key == Key::Function(1) {
            self.help(tx);
            return true;
        }
        // The dialog has all other keys to itself, and closes itself with Escape.
        if self.settings_open {
            return false;
        }
        if self.viewer.is_some() {
            match event.key {
                Key::Escape => self.close(tx),
                Key::Left => {
                    self.stop_slideshow();
                    self.step(false);
                }
                Key::Right => {
                    self.stop_slideshow();
                    self.step(true);
                }
                Key::Up | Key::Down => self.stop_slideshow(),
                Key::Enter => {
                    if let Some(key) = self.viewer.as_ref().map(|v| v.key.clone()) {
                        self.click(&key, false);
                    }
                }
                _ if space => self.close(tx),
                _ => return false,
            }
            return true;
        }
        if command(',') {
            self.settings_open = true;
            return true;
        }
        if command('a') {
            self.select_all();
            return true;
        }
        if command('d') {
            self.select_new();
            return true;
        }
        if event.key == Key::Escape {
            self.clear_selection();
            self.dismiss();
            return true;
        }
        // A focused button has the other keys to itself.
        if tx.focused().is_some() {
            return false;
        }
        match event.key {
            Key::Enter => match self.cursor.clone() {
                Some(key) => self.click(&key, event.mods.shift),
                None => return false,
            },
            Key::Left => self.walk(Way::Left, tx),
            Key::Right => self.walk(Way::Right, tx),
            Key::Up => self.walk(Way::Up, tx),
            Key::Down => self.walk(Way::Down, tx),
            _ if space => match self.cursor.clone() {
                Some(key) => self.open(&key),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    pub fn close(&mut self, tx: &mut Tx) {
        self.stop_slideshow();
        self.viewer = None;
        if let Some(cursor) = &self.cursor {
            tx.scroll_into_view(cursor.clone());
        }
    }

    fn walk(&mut self, way: Way, tx: &mut Tx) {
        let at = self.cursor.as_deref().and_then(|c| self.position(c));
        let lens: Vec<_> = self.days.iter().map(|d| d.shots.len()).collect();
        let to = at.map_or(0, |at| neighbour(&lens, at, self.columns.get(), way));
        let key = self.shown().nth(to).map(|i| self.shots[i].key.clone());
        if let Some(key) = key {
            tx.scroll_into_view(key.clone());
            self.cursor = Some(key);
        }
    }

    pub fn folder_name(&self) -> String {
        crate::platform::short(&self.target)
    }
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// The tile next to `at` in a grid whose days have `lens` tiles in rows of `columns`.
fn neighbour(lens: &[usize], at: usize, columns: usize, way: Way) -> usize {
    let total: usize = lens.iter().sum();
    let columns = columns.max(1);
    let (mut day, mut start) = (0, 0);
    while day < lens.len() && start + lens[day] <= at {
        start += lens[day];
        day += 1;
    }
    if day == lens.len() {
        return total.saturating_sub(1);
    }
    let (i, len) = (at - start, lens[day]);
    let column = i % columns;
    match way {
        Way::Left => at.saturating_sub(1),
        Way::Right => (at + 1).min(total - 1),
        Way::Up if i >= columns => at - columns,
        Way::Up if day == 0 => at,
        Way::Up => {
            let len = lens[day - 1];
            let last_row = (len - 1) / columns * columns;
            start - len + (last_row + column).min(len - 1)
        }
        Way::Down if i + columns < len => at + columns,
        // The last row is shorter: go to its end.
        Way::Down if i / columns < (len - 1) / columns => start + len - 1,
        Way::Down if day + 1 == lens.len() => at,
        Way::Down => start + len + column.min(lens[day + 1] - 1),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::model::file;

    const DAY: i64 = 86_400;
    const NOON: i64 = 1_598_270_400;

    pub fn card() -> Vec<RemoteFile> {
        vec![
            file("/1", "A.JPG", 10, NOON),
            file("/1", "A.RAF", 50, NOON),
            file("/1", "B.JPG", 11, NOON + 60),
            file("/1", "C.JPG", 12, NOON + DAY),
            file("/1", "D.MOV", 99, NOON + DAY + 60),
        ]
    }

    pub fn app() -> App {
        let mut app = App::new(None);
        app.event(Event::Connected("X100V".into()));
        app.event(Event::Listed { files: card(), done: true });
        app
    }

    fn names(app: &App) -> Vec<&str> {
        app.shown().map(|i| app.shots[i].name.as_str()).collect()
    }

    fn selected(app: &App) -> Vec<&str> {
        app.shots.iter().filter(|s| app.selected.contains(&s.key)).map(|s| s.name.as_str()).collect()
    }

    fn key(app: &App, name: &str) -> String {
        app.shots.iter().find(|s| s.name == name).unwrap().key.clone()
    }

    #[test]
    fn clicks_toggle_and_shift_extends() {
        let mut app = app();
        assert_eq!(names(&app), ["D", "C", "B", "A"]);
        let (a, c, d) = (key(&app, "A"), key(&app, "C"), key(&app, "D"));
        app.click(&c, false);
        app.click(&a, true);
        assert_eq!(selected(&app), ["C", "B", "A"]);
        app.click(&d, true);
        assert_eq!(selected(&app), ["D", "C", "B", "A"]);
        app.click(&a, false);
        assert_eq!(selected(&app), ["D", "C", "B"]);
    }

    #[test]
    fn days_select_and_clear_as_a_whole() {
        let mut app = app();
        app.click(&key(&app, "C"), false);
        app.toggle_day(0);
        assert_eq!(selected(&app), ["D", "C"]);
        app.toggle_day(0);
        assert!(selected(&app).is_empty());
    }

    #[test]
    fn filters_and_select_new_follow_the_target_folder() {
        let mut app = app();
        app.index.insert("B.JPG".into(), 11);
        app.index.insert("A.JPG".into(), 10);
        app.refresh();
        // A's RAW is missing, so with both formats it is still new.
        app.set_filter(Filter::New);
        assert_eq!(names(&app), ["D", "C", "A"]);
        app.set_format(Format::Jpeg);
        assert_eq!(names(&app), ["D", "C"]);
        app.select_new();
        assert_eq!(selected(&app), ["D", "C"]);
        app.set_filter(Filter::Videos);
        assert_eq!(names(&app), ["D"]);
    }

    #[test]
    fn the_plan_counts_what_is_missing() {
        let mut app = app();
        app.select_all();
        app.index.insert("B.JPG".into(), 11);
        assert_eq!(app.plan(), Plan { shots: 4, files: 4, bytes: 10 + 50 + 12 + 99, present: 1, lacking: 0 });
        app.set_format(Format::Raw);
        assert_eq!(app.plan(), Plan { shots: 4, files: 2, bytes: 50 + 99, present: 0, lacking: 2 });
    }

    #[test]
    fn a_finished_batch_reports_failures_and_keeps_them_selected() {
        let mut app = app();
        app.click(&key(&app, "B"), false);
        app.click(&key(&app, "C"), false);
        app.download();
        let (b, c) = (Arc::new(card()[2].clone()), Arc::new(card()[3].clone()));
        app.event(Event::FileStarted(b.clone()));
        app.event(Event::FileProgress(5));
        let Transfer::Running(p) = &app.transfer else { panic!("running") };
        assert_eq!((p.files, p.bytes, p.total_done()), (2, 23, 5));
        app.event(Event::FileDone(b, Ok(Saved::New("B.JPG".into()))));
        app.event(Event::FileDone(c, Err(Text::same("no"))));
        app.event(Event::BatchDone(End::Complete));
        let Transfer::Finished(p, End::Complete) = &app.transfer else { panic!("finished") };
        assert_eq!((p.saved, p.failed.len()), (1, 1));
        assert_eq!(selected(&app), ["C"]);
        assert!(app.downloaded.contains(&key(&app, "B")));
    }

    #[test]
    fn selection_survives_a_replug() {
        let mut app = app();
        app.click(&key(&app, "B"), false);
        app.event(Event::Lost);
        app.event(Event::Searching);
        assert_eq!(app.link, Link::Lost);
        app.event(Event::Listed { files: card(), done: true });
        assert_eq!((selected(&app), &app.link), (vec!["B"], &Link::Ready));
    }

    #[test]
    fn the_viewer_steps_through_what_is_shown() {
        let mut app = app();
        app.set_filter(Filter::Photos);
        app.open(&key(&app, "C"));
        app.step(false);
        assert_eq!(app.place(), Some((1, 3)));
        app.step(true);
        app.step(true);
        app.step(true);
        assert_eq!((app.viewed().unwrap().name.as_str(), app.place()), ("A", Some((3, 3))));
    }

    #[test]
    fn arrows_cross_days() {
        // Day one: 0 1 2 / 3 4; day two: 5.
        let go = |at, way| neighbour(&[5, 1], at, 3, way);
        assert_eq!([go(0, Way::Down), go(2, Way::Down), go(4, Way::Down)], [3, 4, 5]);
        assert_eq!([go(5, Way::Up), go(4, Way::Up), go(1, Way::Up)], [3, 1, 1]);
        assert_eq!([go(4, Way::Right), go(5, Way::Right), go(0, Way::Left), go(5, Way::Down)], [5, 5, 0, 5]);
    }

    #[test]
    fn scrolling_maps_grid_items_to_shots() {
        let mut app = app();
        app.scrolled(0..2);
        assert_eq!(app.visible, [0]);
        app.scrolled(2..5);
        assert_eq!(app.visible, [1, 2]);
        app.scrolled(3..99);
        assert_eq!(app.visible, [2, 3]);
    }
}
