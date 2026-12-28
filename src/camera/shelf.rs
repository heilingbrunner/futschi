//! Thumbnails that are already on disk, on a thread of their own: they need no camera, so they
//! show even while it is busy with a long read. What isn't there is passed on to the camera.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use super::worker::{Command, Event};
use crate::cache::ThumbCache;
use crate::model::RemoteFile;
use crate::thumb;

pub enum Ask {
    /// The files on screen that still need a thumbnail; replaces the previous list.
    Visible(Vec<Arc<RemoteFile>>),
    /// Everything on the card, for when nothing more urgent is left.
    All(Vec<Arc<RemoteFile>>),
}

/// Files looked up before checking for something more urgent.
const STEP: usize = 32;

/// Runs until every sender of [`Ask`] is gone.
pub fn spawn(
    cache: ThumbCache,
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    camera: Sender<Command>,
) -> Sender<Ask> {
    let (asks, inbox) = channel();
    let shelf = Shelf { cache, events, wake, sent: HashSet::new() };
    let run = move || shelf.run(&inbox, &camera);
    std::thread::Builder::new().name("thumbnails".into()).spawn(run).expect("the system can start a thread");
    asks
}

struct Shelf {
    cache: ThumbCache,
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    sent: HashSet<String>,
}

impl Shelf {
    fn run(mut self, inbox: &Receiver<Ask>, camera: &Sender<Command>) {
        let (mut visible, mut all) = (None, VecDeque::new());
        loop {
            loop {
                let idle = visible.is_none() && all.is_empty();
                let ask = if idle { inbox.recv().map_err(|_| TryRecvError::Disconnected) } else { inbox.try_recv() };
                match ask {
                    Ok(Ask::Visible(files)) => visible = Some(files),
                    Ok(Ask::All(files)) => all = files.into(),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            let _ = match visible.take() {
                Some(files) => camera.send(Command::Visible(self.serve(files))),
                None => {
                    let mut step: Vec<_> = all.drain(..STEP.min(all.len())).collect();
                    step.retain(|f| !self.sent.contains(&f.id()));
                    camera.send(Command::Rest(self.serve(step)))
                }
            };
        }
    }

    /// Sends the thumbnails that are here and returns the files that have none.
    fn serve(&mut self, files: Vec<Arc<RemoteFile>>) -> Vec<Arc<RemoteFile>> {
        let mut missing = Vec::new();
        for file in files {
            match self.cache.get(&file) {
                Some(raw) => {
                    self.sent.insert(file.id());
                    let picture = thumb::decode(&raw, file.shape());
                    let _ = self.events.send(Event::Thumb(file, picture));
                }
                None => missing.push(file),
            }
        }
        (self.wake)();
        missing
    }
}
