mod download_bar;
mod grid;
mod settings;
mod toolbar;
mod viewer;

use std::cell::OnceCell;

use rune::{Cx, El, Icon, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Callout, Kit, MenuItem, Spinner, context_menu, glyphs};

use crate::lang::{Lang, Text};
use crate::platform::LibraryFrom;
use crate::settings::FontSize;
use crate::state::{App, Link};

pub static PLAY: Icon =
    Icon { name: "futschi-play", view: 16.0, body: r#"<path d="M5 3.5V12.5L12.5 8Z" fill="currentColor"/>"# };
static GEAR: Icon = Icon {
    name: "futschi-gear",
    view: 24.0,
    body: r#"<path d="M10.24 5.64L10.46 3.03L13.54 3.03L13.76 5.64L15.25 6.26L17.25 4.57L19.43 6.75L17.74 8.75L18.36 10.24L20.97 10.46L20.97 13.54L18.36 13.76L17.74 15.25L19.43 17.25L17.25 19.43L15.25 17.74L13.76 18.36L13.54 20.97L10.46 20.97L10.24 18.36L8.75 17.74L6.75 19.43L4.57 17.25L6.26 15.25L5.64 13.76L3.03 13.54L3.03 10.46L5.64 10.24L6.26 8.75L4.57 6.75L6.75 4.57L8.75 6.26Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" fill="none"/><circle cx="12" cy="12" r="2.8" stroke="currentColor" stroke-width="1.6" fill="none"/>"#,
};
static HELP: Icon = Icon {
    name: "futschi-help",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="9" stroke="currentColor" stroke-width="1.6" fill="none"/><path d="M9.4 9.6C9.4 8.1 10.5 7.1 12 7.1C13.5 7.1 14.6 8.1 14.6 9.5C14.6 11.4 12 11.6 12 13.7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="12" cy="16.7" r="1.05" fill="currentColor"/>"#,
};
static CAMERA: Icon = Icon {
    name: "futschi-camera",
    view: 24.0,
    body: r#"<path d="M4 8H7.5L9 5.5H15L16.5 8H20V18.5H4Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" fill="none"/><circle cx="12" cy="13" r="3.2" stroke="currentColor" stroke-width="1.3" fill="none"/>"#,
};

/// The theme tokens, built once per scheme and font size.
fn kit(dark: bool, size: FontSize) -> &'static Kit {
    thread_local!(static KITS: [[OnceCell<&'static Kit>; 4]; 2] = const { [const { [const { OnceCell::new() }; 4] }; 2] });
    let build = || &*Box::leak(Box::new(Kit::neutral(dark).with_text_scale(size.scale())));
    KITS.with(|kits| *kits[dark as usize][size as usize].get_or_init(build))
}

/// A length that holds text, for the font size in use.
fn scaled(k: &Kit, length: f32) -> f32 {
    (length * k.text_scale()).round()
}

/// Whether the bars lack the room to show everything. At the normal font size that takes a window
/// smaller than the smallest one the app asks for.
fn narrow(k: &Kit, width: f32) -> bool {
    width < crate::MIN_SIZE.0 * k.text_scale()
}

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    // Clicking a button must not take the arrow keys and Space away from the photos.
    cx.keyboard_focus_only();
    let (k, l) = (kit(s.theme.is_dark(cx.system_dark()), s.font_size), s.lang());
    let size = cx.window_size();
    let body = match &s.link {
        _ if !s.shots.is_empty() => grid::view(s, k, size.0),
        Link::Ready => message(
            k,
            l.pick("No photos on the card", "Keine Fotos auf der Karte"),
            l.pick(
                "Take some pictures, then plug the camera in again.",
                "Machen Sie ein paar Aufnahmen und schließen Sie die Kamera wieder an.",
            ),
        ),
        Link::Reading => waiting(
            k,
            &l.pick(format!("Reading {}", s.model), format!("{} wird gelesen", s.model)),
            l.pick(
                "Just after the camera was switched on, a full card can take a minute or two.",
                "Kurz nach dem Einschalten der Kamera kann eine volle Karte ein bis zwei Minuten dauern.",
            ),
        ),
        Link::Trouble(e) => message(k, l.pick(CLOSED.0, CLOSED.1), &trouble(l, e)),
        Link::NoLibrary => no_library(k, l, s.library_from),
        Link::Searching | Link::Lost => message(
            k,
            l.pick("Connect your camera", "Schließen Sie Ihre Kamera an"),
            l.pick(
                "Plug it in by USB and switch it on. If nothing happens, set\n\
                 CONNECTION SETTING › CONNECTION MODE to USB CARD READER\n\
                 and plug it in again.",
                "Verbinden Sie sie per USB und schalten Sie sie ein. Wenn nichts passiert, stellen Sie\n\
                 VERBINDUNGS-EINSTELLUNG › VERBINDUNGSMODUS auf USB-KARTENLESER\n\
                 und schließen Sie sie noch einmal an.",
            ),
        ),
    };
    let mut page = col().w_full().h_full().fill(k.c.bg_base).child(toolbar::view(s, k, size.0));
    if let Some(banner) = banner(s, k) {
        page = page.child(banner);
    }
    page = page.child(body).child(download_bar::view(s, k, size.0));
    if s.viewer.is_some() {
        page = page.child(viewer::view(s, size));
    }
    let mut layer = Vec::new();
    settings::dialog(s, k, &mut layer);
    let photo_menu = s.photo_menu.as_ref().map(|menu| menu.point);
    let page = context_menu("photo-menu", page, photo_menu)
        .label(l.pick("Slideshow", "Diashow"))
        .item(
            MenuItem::new(l.pick("Slideshow forward", "Diashow vorwärts"))
                .on_select(|s: &mut App| s.start_slideshow(true)),
        )
        .item(
            MenuItem::new(l.pick("Slideshow backward", "Diashow rückwärts"))
                .on_select(|s: &mut App| s.start_slideshow(false)),
        )
        .on_close(|s: &mut App| s.photo_menu = None)
        .build(k, &mut layer);
    page.children(layer)
}

const CLOSED: (&str, &str) = ("The camera can't be opened", "Die Kamera kann nicht geöffnet werden");

fn trouble(l: Lang, error: &Text) -> String {
    let advice = l.pick(
        "Close other programs that may be using it, or plug it in again.",
        "Schließen Sie andere Programme, die sie vielleicht verwenden, oder stecken Sie sie neu an.",
    );
    format!("{}\n{advice}", error.get(l))
}

fn banner(s: &App, k: &Kit) -> Option<El> {
    if s.shots.is_empty() {
        return None;
    }
    let l = s.lang();
    let callout = match &s.link {
        Link::Lost => Callout::warning()
            .title(l.pick("Camera disconnected", "Verbindung zur Kamera getrennt"))
            .description(l.pick(
                "Your selection is kept. Plug the camera in again to go on.",
                "Ihre Auswahl bleibt erhalten. Schließen Sie die Kamera wieder an, um weiterzumachen.",
            )),
        Link::Trouble(e) => Callout::danger().title(l.pick(CLOSED.0, CLOSED.1)).description(trouble(l, e)),
        _ => return None,
    };
    Some(col().key("banner").w_full().px(16.0).pb(10.0).child(callout.build(k)))
}

fn message(k: &Kit, title: &str, detail: &str) -> El {
    let mut lines = col().items_center().gap(3.0);
    for line in detail.lines() {
        lines = lines.child(text(line).font(k.ty.body).color(k.c.text_muted));
    }
    let large = rune::tok::type_::TITLE;
    let large = rune::TextStyle { size: large.size * k.text_scale(), ..large };
    centred("message")
        .child(icon(&CAMERA, 56.0).color(k.c.icon_faint))
        .child(text(title).font(large).color(k.c.text_base))
        .child(lines)
}

fn no_library(k: &Kit, l: Lang, from: LibraryFrom) -> El {
    let title = l.pick("libgphoto2 is missing", "libgphoto2 fehlt");
    let install: &[_] = match from {
        LibraryFrom::System => &[
            ("Arch", "sudo pacman -S libgphoto2"),
            ("Fedora", "sudo dnf install libgphoto2"),
            ("Ubuntu 24.04", "sudo apt install libgphoto2-6t64"),
        ],
        LibraryFrom::Homebrew => &[("Homebrew", "brew install libgphoto2")],
        LibraryFrom::App => {
            let again = l.pick(
                "This Futschi.app is incomplete. Please download it again.",
                "Diese Futschi.app ist unvollständig. Bitte laden Sie sie noch einmal herunter.",
            );
            return message(k, title, again);
        }
        LibraryFrom::Zip => {
            let unpack = l.pick(
                "Unpack the whole zip and start futschi.exe from there: it needs the other files next to it.\n\
                 If you built Futschi yourself, the README says what it needs.",
                "Entpacken Sie die ganze Zip-Datei und starten Sie futschi.exe von dort: Es braucht die anderen\n\
                 Dateien daneben. Haben Sie Futschi selbst gebaut, steht in der README, was es braucht.",
            );
            return message(k, title, unpack);
        }
    };
    let mut commands = col().gap(6.0);
    for &(system, command) in install {
        let name = text(system).font(k.ty.body).color(k.c.text_faint);
        commands = commands.child(
            row()
                .items_center()
                .child(el().w(scaled(k, 110.0)).child(name))
                .child(text(command).font(k.ty.mono).color(k.c.text_base).selectable(true)),
        );
    }
    let detail = l.pick(
        "Futschi needs this library to talk to cameras. Install it in a terminal:",
        "Futschi braucht diese Bibliothek für die Kamera. Installieren Sie sie in einem Terminal:",
    );
    let after = l.pick("Futschi goes on by itself after that.", "Danach macht Futschi von selbst weiter.");
    message(k, title, detail).child(commands).child(text(after).font(k.ty.body).color(k.c.text_muted))
}

fn waiting(k: &Kit, title: &str, detail: &str) -> El {
    centred("waiting")
        .child(Spinner::new().size(28.0).build(k))
        .child(text(title).font(k.ty.body_medium).color(k.c.text_base))
        .child(text(detail).font(k.ty.body).color(k.c.text_muted))
}

fn centred(key: &str) -> El {
    col().key(key).w_full().grow(1.0).min_h(0.0).center().gap(14.0)
}

fn nothing_matches(k: &Kit, l: Lang) -> El {
    use crate::state::Filter;
    centred("nothing")
        .child(icon(&glyphs::CIRCLE_CHECK, 40.0).color(k.c.icon_faint))
        .child(
            text(l.pick("Nothing to show with this filter", "Mit diesem Filter gibt es nichts zu zeigen"))
                .font(k.ty.body_medium)
                .color(k.c.text_muted),
        )
        .child(
            Button::new(l.pick("Show all", "Alle zeigen"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut App| s.set_filter(Filter::All))
                .build(k),
        )
}
