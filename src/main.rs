//! Futschi: browse the photos on a camera and download the ones you want.

// No console window behind the app.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cache;
mod camera;
mod download;
mod exif;
mod help;
mod lang;
mod model;
mod platform;
mod settings;
mod state;
mod thumb;
mod ui;
#[cfg(test)]
mod ui_tests;

use std::path::PathBuf;
use std::time::Duration;

use camera::Connector;
use camera::fake::{FakeCamera, FakeConnector};
use camera::gphoto::GphotoConnector;
use camera::worker::Worker;
use lang::Lang;
use rune::{AppSpec, Waker};
use settings::{Settings, Theme};
use state::App;

/// The smallest window, in points.
const MIN_SIZE: (f32, f32) = (820.0, 480.0);

/// `--fake <dir>` uses the pictures in a directory as the camera.
fn fake_dir() -> Option<PathBuf> {
    let mut args = rune::extra_args().iter();
    args.find(|a| *a == "--fake")?;
    args.next().map(PathBuf::from)
}

fn init() -> App {
    // Trying things out must not change the real settings.
    let mut app = App::new(fake_dir().is_none().then(Settings::path));
    app.system = Lang::preferred(&rune::system_languages());
    app
}

fn setup(app: &mut App, waker: Waker) {
    let fake = fake_dir();
    let cache = fake.is_none().then(|| platform::cache_dir().join("thumbs"));
    let connector = move || match fake {
        Some(dir) => Box::new(FakeConnector(FakeCamera::from_dir(&dir))) as Box<dyn Connector>,
        None => Box::new(GphotoConnector),
    };
    app.start(Worker::spawn(connector, cache::ThumbCache::new(cache), waker.clone()), waker);
}

fn app(init: fn() -> App, setup: fn(&mut App, Waker), theme: Theme) -> rune::App<App> {
    let spec = AppSpec {
        min_size: Some(MIN_SIZE),
        setup: Some(setup),
        poll: Some(|s, _, _| s.poll()),
        ..AppSpec::new("Futschi", (1280.0, 840.0), init, ui::view)
    };
    rune::App::new(spec)
        .app_id("futschi")
        .color_scheme(theme.scheme())
        .on_key_capture(|s, event, tx| s.key(event, tx))
        // Files may have been moved or deleted while another window was in front.
        .on_focus(|s, focused, _| {
            if focused {
                s.scan();
            }
        })
        // The window goes at once; the camera gets the time it needs.
        .on_quit_cleanup(Duration::from_secs(180), |s, cleanup, _| {
            let worker = s.closing();
            std::thread::spawn(move || {
                drop(worker);
                cleanup.finish();
            });
        })
        .on_quit(|s, _| s.stop())
}

fn main() {
    platform::use_bundled_camera_drivers();
    platform::set_icon();
    // The window needs its theme before there is any state.
    let theme = if fake_dir().is_some() { Theme::System } else { Settings::load(&Settings::path()).theme };
    app(init, setup, theme).run();
}
