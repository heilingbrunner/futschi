//! Camera, filter and quick selection.

use rune::{El, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, SegmentedControl, Spinner, glyphs};

use crate::state::{App, Filter, Link};

pub fn view(s: &App, k: &Kit, width: f32) -> El {
    let l = s.lang();
    let (dot, name) = match &s.link {
        Link::Ready => (k.c.success.icon, s.model.clone()),
        Link::Reading => (k.c.warning.icon, s.model.clone()),
        Link::Trouble(_) | Link::NoLibrary => {
            (k.c.danger.icon, l.pick("Camera unavailable", "Kamera nicht verfügbar").into())
        }
        Link::Searching => (k.c.icon_faint, l.pick("No camera", "Keine Kamera").into()),
        Link::Lost => (k.c.warning.icon, format!("{} ({})", s.model, l.pick("disconnected", "getrennt"))),
    };
    let light = el().size(8.0, 8.0).radius(4.0).fill(dot);
    let mut camera = row().grow(1.0).min_w(0.0).items_center().gap(9.0);
    if super::narrow(k, width) && !s.shots.is_empty() {
        camera = camera.child(light.help(name));
        if s.link == Link::Reading {
            camera = camera.child(Spinner::new().size(14.0).build(k));
        }
        return finish(s, k, camera);
    }
    camera = camera.child(light).child(text(name).font(k.ty.body_medium).color(k.c.text_base).truncate());
    if !s.shots.is_empty() {
        let count = s.shown().count();
        if s.link == Link::Reading {
            camera = camera.child(Spinner::new().size(14.0).build(k)).child(
                text(l.pick("Reading the card…", "Karte wird gelesen…"))
                    .font(k.ty.body)
                    .color(k.c.text_faint)
                    .truncate(),
            );
            return finish(s, k, camera);
        }
        let items = if count == 1 { l.pick("item", "Aufnahme") } else { l.pick("items", "Aufnahmen") };
        let label = format!("{} {items}", l.number(count));
        camera = camera.child(text(label).font(k.ty.body).color(k.c.text_faint));
    }

    finish(s, k, camera)
}

/// Puts what can be done with the photos next to the `camera` part.
fn finish(s: &App, k: &Kit, camera: El) -> El {
    let l = s.lang();
    let mut bar = row().key("toolbar").w_full().h(56.0).px(16.0).gap(16.0).items_center().child(camera);
    let gear = IconButton::new(&super::GEAR)
        .variant(IconButtonVariant::Ghost)
        .label(l.pick("Settings", "Einstellungen"))
        .on_press(|s: &mut App| s.settings_open = true)
        .build(k)
        .key("settings-button");
    let help = IconButton::new(&super::HELP)
        .variant(IconButtonVariant::Ghost)
        .label(l.pick("Help", "Hilfe"))
        .on_press(|s: &mut App, tx: &mut Tx| s.help(tx))
        .build(k)
        .key("help-button");
    // Ends like closing the window does: a download is stopped cleanly and the camera closed.
    let quit = IconButton::new(&glyphs::CLOSE)
        .variant(IconButtonVariant::Ghost)
        .label(l.pick("Quit", "Beenden"))
        .on_press(|_: &mut App, tx: &mut Tx| tx.quit())
        .build(k)
        .key("quit-button");
    let icons = row().gap(4.0).child(gear).child(help).child(quit);
    if s.shots.is_empty() {
        return bar.child(icons);
    }
    let current = Filter::ALL.iter().position(|f| *f == s.filter);
    bar = bar.child(
        SegmentedControl::new(&Filter::ALL.map(|f| f.label(l)), current)
            .key("filter")
            .label(l.pick("Show", "Anzeigen"))
            .fit()
            .on_pick(|s: &mut App, i, tx: &mut Tx| {
                tx.instant();
                s.set_filter(Filter::ALL[i]);
            })
            .build(k),
    );
    let new = s.new_count();
    bar.child(
        row()
            .grow(1.0)
            .justify_end()
            .gap(8.0)
            .child(
                Button::new(l.pick("Clear", "Abwählen"))
                    .variant(ButtonVariant::Ghost)
                    .shortcut("escape")
                    .disabled(s.selected.is_empty())
                    .on_press(|s: &mut App| s.clear_selection())
                    .build(k)
                    .key("clear"),
            )
            .child(
                Button::new(format!("{} ({})", l.pick("Select new", "Neue auswählen"), l.number(new)))
                    .variant(ButtonVariant::Neutral)
                    .shortcut("cmd+d")
                    .help(l.pick(
                        "Select everything that is not in the target folder yet",
                        "Alles auswählen, was noch nicht im Zielordner ist",
                    ))
                    .disabled(new == 0)
                    .on_press(|s: &mut App| s.select_new())
                    .build(k)
                    .key("select-new"),
            )
            .child(icons),
    )
}
