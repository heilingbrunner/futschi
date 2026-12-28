//! Camera, filter and quick selection.

use rune::{El, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, SegmentedControl, Spinner};

use crate::state::{App, Filter, Link};

pub fn view(s: &App, k: &Kit) -> El {
    let (dot, name) = match &s.link {
        Link::Ready => (k.c.success.icon, s.model.clone()),
        Link::Reading => (k.c.warning.icon, s.model.clone()),
        Link::Trouble(_) => (k.c.danger.icon, "Camera unavailable".into()),
        Link::Searching => (k.c.icon_faint, "No camera".into()),
        Link::Lost => (k.c.warning.icon, format!("{} (disconnected)", s.model)),
    };
    let mut camera = row()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(9.0)
        .child(el().size(8.0, 8.0).radius(4.0).fill(dot))
        .child(text(name).font(k.ty.body_medium).color(k.c.text_base).truncate());
    if !s.shots.is_empty() {
        let count = s.shown().count();
        if s.link == Link::Reading {
            camera = camera
                .child(Spinner::new().size(14.0).build(k))
                .child(text("Reading the card…").font(k.ty.body).color(k.c.text_faint).truncate());
            return finish(s, k, camera);
        }
        let label = if count == 1 { "1 item".into() } else { format!("{} items", grouped(count)) };
        camera = camera.child(text(label).font(k.ty.body).color(k.c.text_faint));
    }

    finish(s, k, camera)
}

/// Puts what can be done with the photos next to the `camera` part.
fn finish(s: &App, k: &Kit, camera: El) -> El {
    let mut bar = row().key("toolbar").w_full().h(56.0).px(16.0).gap(16.0).items_center().child(camera);
    let gear = IconButton::new(&super::GEAR)
        .variant(IconButtonVariant::Ghost)
        .label("Settings")
        .on_press(|s: &mut App| s.settings_open = true)
        .build(k)
        .key("settings-button");
    let help = IconButton::new(&super::HELP)
        .variant(IconButtonVariant::Ghost)
        .label("Help")
        .on_press(|s: &mut App, tx: &mut Tx| s.help(tx))
        .build(k)
        .key("help-button");
    let icons = row().gap(4.0).child(gear).child(help);
    if s.shots.is_empty() {
        return bar.child(icons);
    }
    let current = Filter::ALL.iter().position(|f| *f == s.filter);
    bar = bar.child(
        SegmentedControl::new(&Filter::LABELS, current)
            .key("filter")
            .label("Show")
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
                Button::new("Clear")
                    .variant(ButtonVariant::Ghost)
                    .shortcut("escape")
                    .disabled(s.selected.is_empty())
                    .on_press(|s: &mut App| s.clear_selection())
                    .build(k)
                    .key("clear"),
            )
            .child(
                Button::new(format!("Select new ({})", grouped(new)))
                    .variant(ButtonVariant::Neutral)
                    .help("Select everything that is not in the target folder yet")
                    .disabled(new == 0)
                    .on_press(|s: &mut App| s.select_new())
                    .build(k)
                    .key("select-new"),
            )
            .child(icons),
    )
}

/// `3,244`.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn thousands_are_grouped() {
        assert_eq!([0, 999, 1000, 1234567].map(super::grouped), ["0", "999", "1,000", "1,234,567"]);
    }
}
