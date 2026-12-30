//! The whole app without a window: a fake camera, real threads, clicks and keys.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, QuitReason, Runtime, Shell, Waker};

use crate::cache::ThumbCache;
use crate::camera::fake::{FakeCamera, FakeConnector, TempDir};
use crate::camera::worker::{End, Event, Worker};
use crate::lang::Lang;
use crate::model::{Format, RemoteFile, file};
use crate::platform::LibraryFrom;
use crate::settings::{DownloadOrder, FontSize, Language, SlideshowInterval, Theme};
use crate::state::{App, Link, Transfer};

const DAY: i64 = 86_400;
const NOON: i64 = 1_598_270_400;

struct Window {
    rt: Runtime<App>,
    dir: TempDir,
    help: TempDir,
    unplugged: Arc<AtomicBool>,
}

impl Window {
    fn open(files: Vec<RemoteFile>) -> Window {
        let mut window = Window::start(FakeCamera::with(files), ThumbCache::new(None));
        window.until("the list", |s| s.link == Link::Ready);
        window
    }

    fn start(camera: FakeCamera, cache: ThumbCache) -> Window {
        let mut rt = crate::app(|| App::new(None), |_, _| {}, Theme::System)
            .headless_runtime((1280.0, 840.0), Env::new(true, 1.0));
        let unplugged = camera.unplugged.clone();
        let waker: Waker = Arc::new(|| {});
        let connector = move || Box::new(FakeConnector(camera)) as Box<dyn crate::camera::Connector>;
        rt.state.start(Worker::spawn(connector, cache, waker.clone()), waker);
        let dir = TempDir::new();
        rt.state.set_target(dir.to_path_buf());
        let help = TempDir::new();
        rt.state.help_dir = help.to_path_buf();
        Window { rt, dir, help, unplugged }
    }

    /// Runs the app until `done`, as its window would.
    fn until(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let start = Instant::now();
        while !done(&self.rt.state) {
            assert!(start.elapsed() < Duration::from_secs(10), "waited too long for {what}");
            self.rt.update(|s, _| {
                s.poll();
            });
            self.rt.frame(1.0 / 60.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        self.rt.frame(1.0 / 60.0);
    }

    fn key(&mut self, key: Key) {
        self.rt.key(KeyEvent { key, mods: Mods::default() });
        self.rt.frame(1.0 / 60.0);
    }

    fn secondary(&mut self, name: &str) {
        let e = self.rt.elements().into_iter().find(|e| e.key.as_deref() == Some(name)).unwrap();
        let (x, y) = (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0);
        self.rt.secondary_down(x, y);
        self.rt.secondary_up(x, y);
        self.rt.frame(1.0 / 60.0);
    }

    /// Clicks the last control with this name.
    fn pick(&mut self, name: &str) {
        let e =
            self.rt.elements().into_iter().rfind(|e| e.accessible_name.as_deref() == Some(name) && e.role != "text");
        let path = e.unwrap_or_else(|| panic!("no {name}")).path;
        self.rt.click(&path);
    }

    /// What the app had the desktop open.
    fn opened(&mut self) -> Vec<PathBuf> {
        let mut paths: Vec<_> = self.rt.take_path_requests().into_iter().map(|r| r.path).collect();
        paths.extend(self.rt.take_open_with_requests().into_iter().flat_map(|r| r.paths));
        paths
    }

    fn saved(&self) -> Vec<String> {
        let mut names: Vec<_> =
            fs::read_dir(&*self.dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    fn selected(&self) -> Vec<&str> {
        let s = &self.rt.state;
        s.shots.iter().filter(|shot| s.selected.contains(&shot.key)).map(|shot| shot.name.as_str()).collect()
    }

    /// The photos that can be seen: in the window and not covered by the day pinned to the top.
    fn on_screen(&self) -> Vec<usize> {
        let elements = self.rt.elements();
        let s = &self.rt.state;
        let covered = elements.iter().find(|e| e.key.as_deref() == Some("scroll")).unwrap().rect[1] + 44.0;
        let seen = |key: &str| {
            let tile = elements.iter().find(|e| e.key.as_deref() == Some(key));
            tile.is_some_and(|e| e.visible[3] > 0.0 && e.visible[1] + e.visible[3] > covered)
        };
        s.shown().filter(|&i| seen(&s.shots[i].key)).collect()
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.rt.state.stop();
    }
}

fn card() -> Vec<RemoteFile> {
    vec![
        file("/1", "A.JPG", 1000, NOON),
        file("/1", "A.RAF", 5000, NOON),
        file("/1", "B.JPG", 1100, NOON + 60),
        file("/1", "C.JPG", 1200, NOON + DAY),
        file("/1", "D.MOV", 9900, NOON + DAY + 60),
    ]
}

#[test]
fn click_and_download() {
    let mut w = Window::open(card());
    w.rt.click(":1:A");
    w.rt.click(":1:D.video");
    assert_eq!(w.selected(), ["D", "A"]);
    w.rt.click("download");
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(..)));
    assert!(matches!(&w.rt.state.transfer, Transfer::Finished(p, End::Complete) if p.saved == 3));
    assert_eq!(w.saved(), ["A.JPG", "A.RAF", "D.MOV"]);
    assert_eq!(w.rt.state.downloaded.len(), 2);
    w.rt.click("dismiss");
    assert!(matches!(w.rt.state.transfer, Transfer::Idle));
}

#[test]
fn download_order_is_a_setting() {
    let mut camera = FakeCamera::with(card());
    camera.slow = true;
    let mut w = Window::start(camera, ThumbCache::new(None));
    w.until("the list", |s| s.link == Link::Ready);
    w.key(Key::Command('a'));
    w.rt.click("settings-button");
    w.pick("Newest first");
    assert_eq!(w.rt.state.download_order, DownloadOrder::Newest);
    w.key(Key::Escape);
    w.rt.click("download");
    w.until(
        "the newest photo",
        |s| matches!(&s.transfer, Transfer::Running(p) if p.current.as_ref().is_some_and(|(name, _)| name == "D.MOV")),
    );
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(..)));
    assert_eq!(w.saved(), ["A.JPG", "A.RAF", "B.JPG", "C.JPG", "D.MOV"]);
}

#[test]
fn keys_select_and_open() {
    let mut w = Window::open(card());
    w.key(Key::Command('a'));
    assert_eq!(w.selected(), ["D", "C", "B", "A"]);
    w.key(Key::Escape);
    assert!(w.selected().is_empty());
    w.key(Key::Right);
    w.key(Key::Right);
    w.key(Key::Enter);
    assert_eq!(w.selected(), ["C"]);
    w.key(Key::Text(" ".into()));
    assert_eq!(w.rt.state.viewed().unwrap().name, "C");
    w.key(Key::Right);
    assert_eq!(w.rt.state.viewed().unwrap().name, "B");
    w.key(Key::Escape);
    assert!(w.rt.state.viewer.is_none());
    assert_eq!(w.selected(), ["C"]);
}

#[test]
fn slideshow_moves_in_both_directions_and_skips_videos() {
    let mut w = Window::open(card());
    w.secondary(":1:C");
    w.pick("Slideshow forward");
    w.until("the full-size photo", |s| s.full_size().is_some());
    assert_eq!(w.rt.state.viewed().unwrap().name, "C");
    w.rt.state.finish_slideshow_interval();
    w.until("the next photo", |s| s.viewed().is_some_and(|shot| shot.name == "B") && s.full_size().is_some());
    assert!(w.rt.state.slideshow.is_some());
    w.rt.state.finish_slideshow_interval();
    w.until("the last photo", |s| s.viewed().is_some_and(|shot| shot.name == "A") && s.full_size().is_some());
    w.rt.state.finish_slideshow_interval();
    w.until("the end of the slideshow", |s| s.slideshow.is_none());

    w.secondary("viewer");
    w.pick("Slideshow backward");
    w.until("the reverse slideshow", |s| s.slideshow.is_some() && s.full_size().is_some());
    w.rt.state.finish_slideshow_interval();
    w.until("the previous photo", |s| s.viewed().is_some_and(|shot| shot.name == "B") && s.full_size().is_some());
    w.rt.state.finish_slideshow_interval();
    w.until("the previous photo", |s| s.viewed().is_some_and(|shot| shot.name == "C") && s.full_size().is_some());
    w.rt.state.finish_slideshow_interval();
    w.until("videos to be skipped", |s| s.slideshow.is_none());
    assert_eq!(w.rt.state.viewed().unwrap().name, "C");
}

#[test]
fn slideshow_stops_on_navigation_and_closing() {
    for stop in [Key::Left, Key::Up, Key::Escape] {
        let mut w = Window::open(card());
        w.secondary(":1:C");
        w.pick("Slideshow forward");
        w.until("the slideshow", |s| s.slideshow.is_some() && s.full_size().is_some());
        w.key(stop);
        assert!(w.rt.state.slideshow.is_none());
    }

    let mut w = Window::open(card());
    w.secondary(":1:C");
    w.pick("Slideshow forward");
    w.until("the slideshow", |s| s.slideshow.is_some() && s.full_size().is_some());
    w.rt.click("viewer-close");
    assert!(w.rt.state.slideshow.is_none() && w.rt.state.viewer.is_none());
}

#[test]
fn key_selects_everything_not_downloaded() {
    let mut w = Window::open(card());
    w.rt.click(":1:C");
    w.rt.click("download");
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(..)));
    w.key(Key::Command('d'));
    assert_eq!(w.selected(), ["D", "B", "A"]);
}

/// After a click on a button the arrow keys still belong to the photos.
#[test]
fn a_click_leaves_the_keys_alone() {
    let mut w = Window::open(card());
    w.rt.click(":1:C");
    w.rt.click("download");
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(..)));
    w.rt.click("dismiss");
    w.key(Key::Text(" ".into()));
    assert_eq!(w.rt.state.viewed().unwrap().name, "C");
}

#[test]
fn the_camera_loads_what_is_on_screen_first() {
    // Uneven days, so a row index can't pass for an item index.
    let files = (0..400).map(|i| file("/1", &format!("P{i:04}.JPG"), 10, NOON - (i / 17) * DAY - i % 17)).collect();
    let mut w = Window::open(files);
    let check = |w: &Window| {
        let (seen, asked) = (w.on_screen(), w.rt.state.on_screen());
        assert!(seen.len() > 5);
        assert_eq!(asked, seen);
    };
    check(&w);
    for _ in 0..12 {
        w.rt.wheel(600.0, 400.0, -437.0);
        w.rt.settle_all();
        w.rt.frame(1.0 / 60.0);
        w.rt.frame(1.0 / 60.0);
        check(&w);
    }
    assert!(w.on_screen()[0] > 50);
}

#[test]
fn unplugging_keeps_the_selection_and_replugging_goes_on() {
    let mut w = Window::open(card());
    w.key(Key::Command('a'));
    w.unplugged.store(true, Ordering::Relaxed);
    w.rt.click("download");
    w.until("the end", |s| matches!(s.transfer, Transfer::Finished(_, End::Lost)) && s.link == Link::Lost);
    assert!(w.saved().is_empty());
    assert_eq!(w.selected().len(), 4);
    w.unplugged.store(false, Ordering::Relaxed);
    w.until("the camera", |s| s.link == Link::Ready);
    w.rt.click("dismiss");
    w.rt.click("download");
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(_, End::Complete)));
    assert_eq!(w.saved(), ["A.JPG", "A.RAF", "B.JPG", "C.JPG", "D.MOV"]);
}

#[test]
fn a_known_card_can_be_browsed_while_it_is_read() {
    let kept = TempDir::new();
    let cache = ThumbCache::new(Some(kept.join("thumbs")));
    cache.put_listing("Fujifilm X100V (simulated)", &card());
    let jpeg = include_bytes!("camera/pixel.jpg").to_vec();
    cache.put(&card()[3], &crate::thumb::RawThumb { jpeg, orientation: 1 });
    // B was replaced by another photo of the same name.
    let mut now = card();
    now[2].size = 1101;
    let camera = FakeCamera::with(now);
    let stuck = camera.stuck.clone();
    stuck.store(true, Ordering::Relaxed);

    let mut w = Window::start(camera, cache);
    w.until("the thumbnail", |s| s.thumbs.values().any(|t| t.pixels.is_some()));
    assert_eq!(w.rt.state.link, Link::Reading);
    assert_eq!(w.on_screen().len(), 4);
    w.rt.click(":1:B");
    w.rt.click(":1:C");
    assert!(!w.rt.state.can_download());
    stuck.store(false, Ordering::Relaxed);
    w.until("the list", |s| s.link == Link::Ready);
    assert_eq!(w.selected(), ["C"]);
    w.rt.click("download");
    w.until("the download", |s| matches!(s.transfer, Transfer::Finished(..)));
    assert_eq!(w.saved(), ["C.JPG"]);
}

#[test]
fn an_unknown_card_shows_thumbnails_while_its_folder_is_read() {
    let files: Vec<_> = (0..100).map(|i| file("/1", &format!("P{i:04}.JPG"), 10, NOON + i)).collect();
    let mut camera = FakeCamera::with(files);
    camera.slow_info = true;
    let mut w = Window::start(camera, ThumbCache::new(None));
    w.until("a thumbnail during the scan", |s| s.link == Link::Reading && !s.thumbs.is_empty());
    assert!(!w.rt.state.shots.is_empty());
    w.until("the complete list", |s| s.link == Link::Ready);
    assert_eq!(w.rt.state.shots.len(), 100);
}

#[test]
fn settings_open_apply_and_close() {
    let mut w = Window::open(card());
    assert!(w.rt.elements().iter().any(|e| e.key.as_deref() == Some("folder")));
    assert!(!w.rt.elements().iter().any(|e| e.key.as_deref() == Some("format")));
    w.rt.click("settings-button");
    assert!(w.rt.state.settings_open);
    assert!(w.rt.elements().iter().any(|e| e.key.as_deref() == Some("settings-format")));
    assert!(!w.rt.elements().iter().any(|e| e.key.as_deref() == Some("settings-folder")));
    w.pick("JPEG");
    assert_eq!(w.rt.state.format, Format::Jpeg);
    w.pick("Dark");
    assert_eq!(w.rt.state.theme, Theme::Dark);
    w.pick("Light");
    assert_eq!(w.rt.state.theme, Theme::Light);
    w.pick("10 seconds");
    assert_eq!(w.rt.state.slideshow_interval, SlideshowInterval::Ten);
    // Keys don't reach the photos behind it, and Escape closes only the dialog.
    w.key(Key::Command('a'));
    assert!(w.selected().is_empty());
    w.key(Key::Escape);
    assert!(!w.rt.state.settings_open);
    w.key(Key::Command(','));
    assert!(w.rt.state.settings_open);
}

#[test]
fn the_thumbnail_cache_can_be_cleared_in_settings() {
    let kept = TempDir::new();
    let cache = ThumbCache::new(Some(kept.join("thumbs")));
    let files = vec![file("/1", "A.JPG", 10, NOON)];
    cache.put(&files[0], &crate::thumb::RawThumb { jpeg: include_bytes!("camera/pixel.jpg").to_vec(), orientation: 1 });
    cache.put_listing("Fujifilm X100V (simulated)", &files);
    let mut w = Window::start(FakeCamera::with(Vec::new()), cache);
    w.until("the list", |s| s.link == Link::Ready);

    w.rt.click("settings-button");
    w.rt.click("clear-cache");
    w.until("the cache to clear", |s| {
        s.notice.as_ref().is_some_and(|notice| notice.get(Lang::En) == "Thumbnail cache cleared")
    });

    assert!(w.rt.elements().iter().any(|e| e.key.as_deref() == Some("clear-cache")));
    assert_eq!(ThumbCache::new(Some(kept.join("thumbs"))).get(&files[0]), None);
}

#[test]
fn the_font_size_changes_at_once_and_fits() {
    let mut w = Window::open(card());
    let rect = |w: &Window, key: &str| w.rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
    w.rt.click("settings-button");
    let mut last = [0.0; 3];
    for (name, size) in ["Small", "Normal", "Large", "Extra large"].into_iter().zip(FontSize::ALL) {
        w.pick(name);
        w.rt.settle_all();
        w.rt.frame(1.0 / 60.0);
        assert_eq!(w.rt.state.font_size, size);
        // The filter, the choice itself and the tiles, whose captions grow.
        let now = [rect(&w, "filter")[3], rect(&w, "font-size")[2], rect(&w, ":1:A")[3]];
        assert!(now.iter().zip(last).all(|(now, last)| *now > last), "{name}: {now:?} after {last:?}");
        last = now;
        let (dialog, choice) = (rect(&w, "settings-dialog"), rect(&w, "font-size"));
        assert!(choice[0] + choice[2] <= dialog[0] + dialog[2], "{name} sticks out");
    }
}

#[test]
fn a_missing_library_is_explained() {
    let mut w = Window::open(Vec::new());
    w.rt.update(|s, _| s.event(Event::NoLibrary));
    w.rt.frame(1.0 / 60.0);
    let shown = |w: &Window, part: &str| {
        w.rt.elements().iter().any(|e| e.accessible_name.as_deref().is_some_and(|name| name.contains(part)))
    };
    for (from, help) in [
        (LibraryFrom::System, "sudo pacman -S libgphoto2"),
        (LibraryFrom::Homebrew, "brew install libgphoto2"),
        (LibraryFrom::App, "download it again"),
        (LibraryFrom::Zip, "Unpack the whole zip"),
    ] {
        w.rt.update(|s, _| s.library_from = from);
        w.rt.frame(1.0 / 60.0);
        assert!(shown(&w, "libgphoto2 is missing") && shown(&w, help), "{from:?}");
    }
    // It was installed.
    w.rt.update(|s, _| s.event(Event::Searching));
    w.rt.frame(1.0 / 60.0);
    assert!(!shown(&w, "libgphoto2"));
}

#[test]
fn the_help_opens_from_everywhere() {
    let mut w = Window::open(card());
    let page = w.help.join("help.html");
    w.rt.click("help-button");
    assert_eq!(w.opened(), *std::slice::from_ref(&page));
    assert!(fs::read_to_string(&page).unwrap().contains("Futschi Help"));
    w.key(Key::Function(1));
    assert_eq!(w.opened(), *std::slice::from_ref(&page));
    w.rt.click("settings-button");
    w.key(Key::Function(1));
    assert_eq!(w.opened(), [page]);
    // Without a page there is nothing to open, and the app says so.
    w.rt.state.help_dir = w.dir.join("file");
    fs::write(w.dir.join("file"), "").unwrap();
    w.key(Key::Function(1));
    assert!(w.opened().is_empty() && w.rt.state.notice.is_some());
}

#[test]
fn an_empty_card_still_offers_help() {
    let mut w = Window::open(Vec::new());
    w.rt.click("help-button");
    assert_eq!(w.opened().len(), 1);
}

#[test]
fn the_x_quits_from_everywhere() {
    for files in [card(), Vec::new()] {
        let mut w = Window::open(files);
        w.rt.click("quit-button");
        assert_eq!(w.rt.take_shell_request(), Some(Shell::Quit));
    }
}

/// What the X sets off, in the middle of a file.
#[test]
fn quitting_during_a_download_leaves_no_part_of_a_file() {
    let mut camera = FakeCamera::with(vec![file("/1", "A.JPG", 1000, NOON)]);
    camera.slow = true;
    let mut w = Window::start(camera, ThumbCache::new(None));
    w.until("the list", |s| s.link == Link::Ready);
    w.key(Key::Command('a'));
    w.rt.click("download");
    w.until(
        "the first bytes",
        |s| matches!(&s.transfer, Transfer::Running(p) if p.current.as_ref().is_some_and(|c| c.1 > 0)),
    );
    assert_eq!(w.saved(), [".A.JPG.futschi-part"]);
    w.rt.request_quit(QuitReason::User);
    assert!(w.rt.quitted());
    assert!(w.saved().is_empty());
}

#[test]
fn the_language_changes_at_once() {
    let mut w = Window::open(card());
    let has = |w: &Window, name: &str| w.rt.elements().iter().any(|e| e.accessible_name.as_deref() == Some(name));
    assert!(has(&w, "Help") && !has(&w, "Hilfe"));
    w.rt.click("settings-button");
    w.pick("Deutsch");
    w.rt.frame(1.0 / 60.0);
    assert!(has(&w, "Hilfe") && !has(&w, "Help"));
    w.key(Key::Function(1));
    assert!(fs::read_to_string(w.help.join("help.html")).unwrap().contains("Futschi-Hilfe"));
    // As the desktop, unless something else was chosen.
    w.rt.state.system = Lang::De;
    w.pick("English");
    assert_eq!(w.rt.state.lang(), Lang::En);
    w.pick("System");
    assert_eq!((w.rt.state.language, w.rt.state.lang()), (Language::System, Lang::De));
}
