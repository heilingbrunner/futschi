//! The camera thread: connects, lists, and then works through a queue ordered by what the
//! person is waiting for.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::shelf::{self, Ask};
use super::{Backend, CamError, Connector, Control};
use crate::cache::ThumbCache;
use crate::download::{self, Saved, TargetIndex};
use crate::exif;
use crate::lang::Text;
use crate::model::{self, Kind, RemoteFile};
use crate::thumb::{self, Picture};

/// How often to look for a camera, or check that it is still there while idle.
const LOOK: Duration = Duration::from_millis(1000);

/// While downloading, at most this many small jobs run between two files.
const BETWEEN_FILES: u32 = 16;

/// How often to show how far a folder has been read.
const SHOW: Duration = Duration::from_millis(500);

pub enum Command {
    /// The files on screen whose thumbnail only the camera has; replaces the previous list.
    Visible(Vec<Arc<RemoteFile>>),
    /// More files whose thumbnail only the camera has.
    Rest(Vec<Arc<RemoteFile>>),
    /// The photo open in the viewer; replaces the previous one.
    Preview(Arc<RemoteFile>),
    Download(Batch),
    /// Deletes the thumbnails kept on this computer.
    ClearCache,
    Quit,
}

pub struct Batch {
    pub files: Vec<Arc<RemoteFile>>,
    pub dir: PathBuf,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug)]
pub enum Event {
    /// No camera is plugged in.
    Searching,
    /// A camera is there but can't be used.
    Trouble(Text),
    /// libgphoto2 is not installed.
    NoLibrary,
    Connected(String),
    /// What is on the card. Until `done`, folders not read yet are as they were last time.
    Listed {
        files: Vec<RemoteFile>,
        done: bool,
    },
    Lost,
    /// `None` when there is no thumbnail to show.
    Thumb(Arc<RemoteFile>, Option<Picture>),
    /// A full-size JPEG.
    Preview(Arc<RemoteFile>, Result<Vec<u8>, Text>),
    FileStarted(Arc<RemoteFile>),
    FileProgress(u64),
    FileDone(Arc<RemoteFile>, Result<Saved, Text>),
    BatchDone(End),
    CacheCleared(Result<(), Text>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Complete,
    Cancelled,
    Lost,
    /// Nothing was downloaded, for this reason.
    Refused(Text),
}

/// The app's end of the camera thread.
pub struct Worker {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
    shelf: Sender<Ask>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn spawn(
        connector: impl FnOnce() -> Box<dyn Connector> + Send + 'static,
        cache: ThumbCache,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Worker {
        let (commands, inbox) = channel();
        let (outbox, events) = channel();
        let shelf = shelf::spawn(cache.clone(), outbox.clone(), wake.clone(), commands.clone());
        let asks = shelf.clone();
        let thread = std::thread::Builder::new()
            .name("camera".into())
            .spawn(move || {
                let mut link =
                    Link { inbox, outbox, wake, cache, shelf: asks, queue: Queue::default(), last: None, quit: false };
                link.run(&mut *connector());
            })
            .expect("the system can start a thread");
        Worker { commands, events, shelf, thread: Some(thread) }
    }

    /// Asks for the thumbnails of the files on screen; replaces the previous list.
    pub fn show(&self, files: Vec<Arc<RemoteFile>>) {
        let _ = self.shelf.send(Ask::Visible(files));
    }
}

impl Drop for Worker {
    /// Closes the connection properly, so the camera is ready for the next program.
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Quit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
struct Queue {
    batch: Option<Batch>,
    /// Position in the batch.
    at: usize,
    between: u32,
    preview: Option<Arc<RemoteFile>>,
    visible: VecDeque<Arc<RemoteFile>>,
    rest: VecDeque<Arc<RemoteFile>>,
    /// Files whose thumbnail was sent, so the background pass skips them.
    sent: HashSet<String>,
    /// Files the camera listed, by [`RemoteFile::id`]. It is never asked for others: what was
    /// remembered may be from another card with the same names.
    known: HashSet<String>,
    /// Whether that is all of them.
    complete: bool,
}

enum Work {
    Save(Arc<RemoteFile>),
    /// The batch is through, or was cancelled.
    EndBatch(End),
    Preview(Arc<RemoteFile>),
    Thumb(Arc<RemoteFile>),
}

impl Queue {
    /// Download, then the open preview, then thumbnails on screen, then all others. A long
    /// download lets a few of the small jobs through between files, so the app stays usable.
    fn next(&mut self) -> Option<Work> {
        if let Some(batch) = &self.batch {
            if batch.cancel.load(Ordering::Relaxed) {
                return Some(Work::EndBatch(End::Cancelled));
            }
            let Some(file) = batch.files.get(self.at).cloned() else {
                return Some(Work::EndBatch(End::Complete));
            };
            if self.at > 0
                && self.between < BETWEEN_FILES
                && let Some(small) = self.small()
            {
                self.between += 1;
                return Some(small);
            }
            self.between = 0;
            self.at += 1;
            return Some(Work::Save(file));
        }
        if let Some(small) = self.small() {
            return Some(small);
        }
        while let Some(file) = self.rest.pop_front() {
            let id = file.id();
            if !self.sent.contains(&id) && self.known.contains(&id) {
                return Some(Work::Thumb(file));
            }
        }
        None
    }

    /// The open preview, then thumbnails on screen. What isn't listed yet waits for that.
    fn small(&mut self) -> Option<Work> {
        if self.complete {
            self.visible.retain(|f| self.known.contains(&f.id()));
        } else if self.preview.as_ref().is_some_and(|f| !self.known.contains(&f.id())) {
            let at = self.visible.iter().position(|f| self.known.contains(&f.id()))?;
            return self.visible.remove(at).map(Work::Thumb);
        }
        if let Some(file) = self.preview.take() {
            return Some(Work::Preview(file));
        }
        let at = self.visible.iter().position(|f| self.known.contains(&f.id()))?;
        self.visible.remove(at).map(Work::Thumb)
    }

    fn start(&mut self, batch: Batch) {
        self.batch = Some(batch);
        self.at = 0;
        self.between = 0;
    }
}

struct Link {
    inbox: Receiver<Command>,
    outbox: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    cache: ThumbCache,
    shelf: Sender<Ask>,
    queue: Queue,
    /// The model of the last camera and what was on it.
    last: Option<(String, Vec<RemoteFile>)>,
    quit: bool,
}

impl Link {
    fn send(&self, event: Event) {
        let _ = self.outbox.send(event);
        (self.wake)();
    }

    fn accept(&mut self, command: Command) {
        match command {
            Command::Visible(files) => self.queue.visible = files.into(),
            Command::Rest(files) => self.queue.rest.extend(files),
            Command::Preview(file) => self.queue.preview = Some(file),
            Command::Download(batch) => self.queue.start(batch),
            Command::ClearCache => {
                self.send(Event::CacheCleared(self.cache.clear().map_err(Into::into)));
            }
            Command::Quit => self.quit = true,
        }
    }

    /// Takes everything waiting; with `wait`, up to [`LOOK`] for the first command.
    fn receive(&mut self, wait: bool) {
        if wait {
            match self.inbox.recv_timeout(LOOK) {
                Ok(command) => self.accept(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => self.quit = true,
            }
        }
        while let Ok(command) = self.inbox.try_recv() {
            self.accept(command);
        }
    }

    fn run(&mut self, connector: &mut dyn Connector) {
        // Only changes are reported, not every look.
        let mut last: Option<Option<CamError>> = None;
        while !self.quit {
            let trouble = match connector.connect() {
                Ok(Some(mut camera)) => {
                    last = None;
                    self.send(Event::Connected(camera.model()));
                    match self.serve(&mut *camera) {
                        Ok(()) => continue,
                        Err(e @ CamError::Other(_)) => Some(e),
                        Err(_) => {
                            self.end_batch(End::Lost);
                            self.queue = Queue::default();
                            self.send(Event::Lost);
                            continue;
                        }
                    }
                }
                Ok(None) => None,
                Err(e) => Some(e),
            };
            if last.as_ref() != Some(&trouble) {
                self.send(match trouble.clone() {
                    None => Event::Searching,
                    Some(CamError::NoLibrary) => Event::NoLibrary,
                    Some(e) => Event::Trouble(e.text()),
                });
                last = Some(trouble);
            }
            self.receive(true);
            // Nothing asked for without a camera can be done.
            self.end_batch(End::Lost);
        }
    }

    /// Works with an open camera until told to quit.
    fn serve(&mut self, camera: &mut dyn Backend) -> Result<(), CamError> {
        self.read_card(camera)?;
        let mut index = TargetIndex::default();
        loop {
            self.receive(false);
            if self.quit {
                return Ok(());
            }
            match self.queue.next() {
                Some(work) => self.work(camera, work, &mut index)?,
                None if !camera.present() => return Err(CamError::Disconnected),
                None => self.receive(true),
            }
        }
    }

    /// Lists the card, newest folder first, showing at once what it held last time.
    fn read_card(&mut self, camera: &mut dyn Backend) -> Result<(), CamError> {
        (self.queue.rest, self.queue.sent) = Default::default();
        (self.queue.known, self.queue.complete) = Default::default();
        let model = camera.model();
        let last = self.last.clone().filter(|(m, _)| *m == model);
        let last = last.map_or_else(|| self.cache.listing(&model), |(_, files)| files);
        if !last.is_empty() {
            self.send(Event::Listed { files: last.clone(), done: false });
            self.ask_all(&last);
        }
        let mut old: HashMap<String, Vec<RemoteFile>> = HashMap::new();
        for file in last {
            old.entry(file.folder.clone()).or_default().push(file);
        }

        let mut files = Vec::new();
        let mut todo = vec![String::from("/")];
        while let Some(folder) = todo.pop() {
            let (mut folders, names) = camera.folder(&folder)?;
            folders.sort();
            todo.extend(folders.iter().map(|name| model::join(&folder, name)));
            let before = files.len();
            let mut shown = Instant::now();
            for name in names {
                let file = camera.info(&folder, &name)?;
                self.queue.known.insert(file.id());
                files.push(file);
                if shown.elapsed() > SHOW {
                    if !old.contains_key(&folder) {
                        self.show(&files, &old);
                    }
                    shown = Instant::now();
                }
                self.receive(false);
                if self.quit {
                    return Ok(());
                }
                if let Some(work) = self.queue.small() {
                    self.work(camera, work, &mut TargetIndex::default())?;
                }
            }
            let same = old.remove(&folder).unwrap_or_default() == files[before..];
            if !same {
                self.show(&files, &old);
            }
            // What is on screen may be in this folder.
            self.receive(false);
            while !self.quit
                && let Some(work) = self.queue.small()
            {
                self.work(camera, work, &mut TargetIndex::default())?;
                self.receive(false);
            }
            if self.quit {
                return Ok(());
            }
        }
        self.queue.complete = true;
        self.cache.put_listing(&model, &files);
        self.send(Event::Listed { files: files.clone(), done: true });
        self.ask_all(&files);
        self.last = Some((model, files));
        Ok(())
    }

    fn show(&self, files: &[RemoteFile], old: &HashMap<String, Vec<RemoteFile>>) {
        let files = files.iter().chain(old.values().flatten()).cloned().collect();
        self.send(Event::Listed { files, done: false });
    }

    /// Has all thumbnails looked up, newest first.
    fn ask_all(&self, files: &[RemoteFile]) {
        let covers = model::pair(files.to_vec()).iter().filter_map(|s| s.cover().cloned()).collect();
        let _ = self.shelf.send(Ask::All(covers));
    }

    fn work(&mut self, camera: &mut dyn Backend, work: Work, index: &mut TargetIndex) -> Result<(), CamError> {
        match work {
            Work::EndBatch(end) => self.end_batch(end),
            Work::Save(file) => self.save(camera, file, index)?,
            Work::Preview(file) if !self.queue.known.contains(&file.id()) => {
                let gone =
                    Text::new("This photo is no longer on the card.", "Dieses Foto ist nicht mehr auf der Karte.");
                self.send(Event::Preview(file, Err(gone)));
            }
            Work::Preview(file) => {
                let jpeg = match camera.read(&file) {
                    Ok(raf) if file.kind() == Some(Kind::Raw) => {
                        let jpeg = exif::raf_jpeg(&raf).map(<[u8]>::to_vec);
                        jpeg.ok_or_else(|| {
                            Text::new("This RAW file has no preview.", "Diese RAW-Datei enthält keine Vorschau.")
                        })
                    }
                    Ok(jpeg) => Ok(jpeg),
                    Err(CamError::Other(e)) => Err(e),
                    Err(e) => return Err(e),
                };
                self.send(Event::Preview(file, jpeg));
            }
            Work::Thumb(file) => {
                let thumb = match camera.thumbnail(&file) {
                    Ok(thumb) => thumb.inspect(|t| self.cache.put(&file, t)),
                    Err(CamError::Other(_)) => None,
                    Err(e) => return Err(e),
                };
                self.queue.sent.insert(file.id());
                let picture = thumb.and_then(|t| thumb::decode(&t, file.shape()));
                self.send(Event::Thumb(file, picture));
            }
        }
        Ok(())
    }

    fn save(
        &mut self,
        camera: &mut dyn Backend,
        file: Arc<RemoteFile>,
        index: &mut TargetIndex,
    ) -> Result<(), CamError> {
        let Some(batch) = &self.queue.batch else { return Ok(()) };
        let (dir, cancel) = (batch.dir.clone(), batch.cancel.clone());
        if self.queue.at == 1 {
            *index = TargetIndex::scan(&dir);
            let needed = batch.files.iter().filter(|f| !index.contains(f)).map(|f| f.size).sum();
            if let Some(reason) = download::refuse(&dir, needed) {
                self.end_batch(End::Refused(reason));
                return Ok(());
            }
        }
        self.send(Event::FileStarted(file.clone()));
        let mut progress = |bytes| self.send(Event::FileProgress(bytes));
        let mut control = Control { cancel: &cancel, progress: &mut progress };
        match download::save(camera, &file, &dir, index, &mut control) {
            Ok(saved) => self.send(Event::FileDone(file, Ok(saved))),
            Err(CamError::Other(e)) => self.send(Event::FileDone(file, Err(e))),
            Err(CamError::Cancelled) => {}
            Err(e @ (CamError::Disconnected | CamError::NoLibrary)) => return Err(e),
        }
        Ok(())
    }

    fn end_batch(&mut self, end: End) {
        if self.queue.batch.take().is_some() {
            self.send(Event::BatchDone(end));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::fake::{FakeCamera, FakeConnector, TempDir};
    use crate::model::file;

    fn f(name: &str) -> Arc<RemoteFile> {
        Arc::new(file("/1", name, 100, 5))
    }

    fn batch(files: Vec<Arc<RemoteFile>>, dir: &std::path::Path) -> Batch {
        Batch { files, dir: dir.into(), cancel: Arc::default() }
    }

    fn drain(q: &mut Queue) -> Vec<String> {
        let mut out = Vec::new();
        while let Some(work) = q.next() {
            out.push(match work {
                Work::Save(f) => format!("save {}", f.name),
                Work::EndBatch(_) => {
                    q.batch = None;
                    "end".into()
                }
                Work::Preview(f) => format!("preview {}", f.name),
                Work::Thumb(f) => {
                    q.sent.insert(f.id());
                    format!("thumb {}", f.name)
                }
            });
        }
        out
    }

    #[test]
    fn work_comes_in_order_of_urgency() {
        let mut q = Queue { rest: [f("a"), f("b"), f("c"), f("other card")].into(), ..Queue::default() };
        q.known = ["a", "b", "c", "p"].map(|n| f(n).id()).into();
        q.visible = [f("b")].into();
        q.preview = Some(f("p"));
        q.start(batch(vec![f("x"), f("y")], std::path::Path::new("/")));
        // The download starts first; small jobs fit between its files; the rest waits.
        let order = ["save x", "preview p", "thumb b", "save y", "end", "thumb a", "thumb c"];
        assert_eq!(drain(&mut q), order);
    }

    #[test]
    fn scrolling_cannot_starve_a_download() {
        let mut q = Queue::default();
        q.start(batch(vec![f("x"), f("y")], std::path::Path::new("/")));
        q.visible = (0..100).map(|i| f(&format!("t{i}"))).collect();
        q.known = q.visible.iter().map(|f| f.id()).collect();
        let order = drain(&mut q);
        assert_eq!(order.iter().position(|o| o == "save y"), Some(1 + BETWEEN_FILES as usize));
    }

    fn worker(camera: FakeCamera) -> Worker {
        Worker::spawn(move || Box::new(FakeConnector(camera)), ThumbCache::new(None), Arc::new(|| {}))
    }

    fn until(w: &Worker, mut want: impl FnMut(&Event) -> bool) -> Event {
        loop {
            let event = w.events.recv_timeout(Duration::from_secs(5)).expect("an event");
            if want(&event) {
                return event;
            }
        }
    }

    #[test]
    fn downloads_a_batch_and_says_so() {
        let dir = TempDir::new();
        let files = vec![file("/1", "A.JPG", 100, 5), file("/1", "A.RAF", 300, 5)];
        let w = worker(FakeCamera::with(files.clone()));
        until(&w, |e| matches!(e, Event::Listed { files, done: true } if files.len() == 2));
        w.commands.send(Command::Download(batch(files.into_iter().map(Arc::new).collect(), &dir))).unwrap();
        let mut saved = 0;
        let end = until(&w, |e| {
            saved += matches!(e, Event::FileDone(_, Ok(Saved::New(_)))) as u32;
            matches!(e, Event::BatchDone(_))
        });
        assert!(matches!(end, Event::BatchDone(End::Complete)));
        assert_eq!(saved, 2);
        assert_eq!(TargetIndex::scan(&dir), {
            let mut i = TargetIndex::default();
            i.insert("A.JPG".into(), 100);
            i.insert("A.RAF".into(), 300);
            i
        });
    }

    #[test]
    fn refuses_a_missing_folder() {
        let a = file("/1", "A.JPG", 100, 5);
        let w = worker(FakeCamera::with(vec![a.clone()]));
        let gone = std::path::Path::new("/definitely/not/here");
        w.commands.send(Command::Download(batch(vec![Arc::new(a)], gone))).unwrap();
        until(&w, |e| matches!(e, Event::BatchDone(End::Refused(_))));
    }

    #[test]
    fn a_missing_library_is_reported_once_and_looked_for_again() {
        struct Late(u32, FakeConnector);
        impl Connector for Late {
            fn connect(&mut self) -> Result<Option<Box<dyn Backend>>, CamError> {
                self.0 += 1;
                if self.0 < 3 { Err(CamError::NoLibrary) } else { self.1.connect() }
            }
        }
        let late = Late(0, FakeConnector(FakeCamera::with(vec![file("/1", "A.JPG", 100, 5)])));
        let w = Worker::spawn(move || Box::new(late), ThumbCache::new(None), Arc::new(|| {}));
        assert!(matches!(until(&w, |_| true), Event::NoLibrary));
        assert!(matches!(until(&w, |_| true), Event::Connected(_)));
    }

    #[test]
    fn unplugging_ends_the_batch_and_replugging_lists_again() {
        let camera = FakeCamera::with(vec![file("/1", "A.JPG", 100, 5)]);
        let unplugged = camera.unplugged.clone();
        let w = worker(camera);
        until(&w, |e| matches!(e, Event::Listed { done: true, .. }));
        unplugged.store(true, Ordering::Relaxed);
        until(&w, |e| matches!(e, Event::Lost));
        until(&w, |e| matches!(e, Event::Searching));
        unplugged.store(false, Ordering::Relaxed);
        until(&w, |e| matches!(e, Event::Listed { done: true, .. }));
    }

    /// A small JPEG of one colour.
    const PIXEL: &[u8] = include_bytes!("pixel.jpg");

    #[test]
    fn a_known_card_shows_while_the_camera_is_still_reading() {
        let dir = TempDir::new();
        let cache = ThumbCache::new(Some(dir.join("thumbs")));
        let files = vec![file("/1", "A.JPG", 100, 5), file("/2", "B.JPG", 100, 6)];
        for f in &files {
            cache.put(f, &crate::thumb::RawThumb { jpeg: PIXEL.into(), orientation: 1 });
        }
        cache.put_listing("Fujifilm X100V (simulated)", &files);
        // One photo was deleted in the camera meanwhile, one was taken.
        let camera = FakeCamera::with(vec![files[0].clone(), file("/2", "C.JPG", 100, 7)]);
        let stuck = camera.stuck.clone();
        stuck.store(true, Ordering::Relaxed);
        let w = Worker::spawn(move || Box::new(FakeConnector(camera)), cache, Arc::new(|| {}));

        let Event::Listed { files: shown, done: false } = until(&w, |e| matches!(e, Event::Listed { .. })) else {
            panic!("not read yet")
        };
        assert_eq!(shown, files);
        let mut pictures = 0;
        until(&w, |e| {
            pictures += matches!(e, Event::Thumb(_, Some(_))) as u32;
            pictures == 2
        });
        // A photo opened now waits for the camera; one that is gone says so.
        w.commands.send(Command::Preview(Arc::new(files[1].clone()))).unwrap();
        stuck.store(false, Ordering::Relaxed);
        let Event::Listed { files: shown, .. } = until(&w, |e| matches!(e, Event::Listed { done: true, .. })) else {
            unreachable!()
        };
        assert_eq!(shown.iter().map(|f| &f.name[..]).collect::<Vec<_>>(), ["C.JPG", "A.JPG"]);
        until(&w, |e| matches!(e, Event::Preview(_, Err(_))));
    }

    #[test]
    fn an_unknown_card_shows_the_newest_folder_first() {
        let camera = FakeCamera::with(vec![file("/D/100", "A.JPG", 100, 5), file("/D/101", "B.JPG", 100, 6)]);
        let w = worker(camera);
        let mut counts = Vec::new();
        until(&w, |e| {
            if let Event::Listed { files, .. } = e {
                assert_eq!(files[0].name, "B.JPG");
                counts.push(files.len());
            }
            matches!(e, Event::Listed { done: true, .. })
        });
        assert_eq!(counts, [1, 2, 2]);
    }
}
