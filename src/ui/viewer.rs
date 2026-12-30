//! One photo, large: zoom with the wheel or a pinch, drag to move, arrows for the next.

use rune::{El, Pixels, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Canvas, IconButton, IconButtonVariant, Spinner, WheelMode, glyphs};

use super::PLAY;
use super::grid::label;
use crate::lang::Text;
use crate::model;
use crate::state::App;

const BAR: f32 = 56.0;

pub fn view(s: &App, window: (f32, f32)) -> El {
    // Photos look best on a dark surround, whatever the system theme.
    let k = super::kit(true, s.font_size);
    let (Some(viewer), Some(shot)) = (&s.viewer, s.viewed()) else { return el() };
    let l = s.lang();
    let mut about = vec![format!("{}, {}", l.date(model::Date::local(shot.time)), model::clock(shot.time))];
    let sizes: Vec<_> = [("JPEG", &shot.jpeg), ("RAW", &shot.raw), ("Video", &shot.video)]
        .into_iter()
        .filter_map(|(kind, f)| Some(format!("{kind} {}", l.bytes(f.as_ref()?.size))))
        .collect();
    about.extend(sizes);

    let selected = s.selected.contains(&shot.key);
    let key = shot.key.clone();
    let place = s.place();
    let ghost = |glyph, name: &str| IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(name);
    let bar = row()
        .w_full()
        .h(BAR)
        .px(12.0)
        .gap(12.0)
        .items_center()
        .child(
            ghost(&glyphs::CLOSE, l.pick("Close", "Schließen"))
                .on_press(|s: &mut App, tx: &mut rune::Tx| s.close(tx))
                .build(k)
                .key("viewer-close"),
        )
        .child(text(shot.name.clone()).font(k.ty.body_medium).color(k.c.text_base))
        .child(text(about.join("  ·  ")).font(k.ty.body).color(k.c.text_muted).truncate().shrink())
        .child(el().grow(1.0))
        .child(
            text(place.map_or(String::new(), |(i, n)| format!("{i} {} {n}", l.pick("of", "von"))))
                .font(k.ty.body)
                .color(k.c.text_faint),
        )
        .child(
            ghost(&glyphs::CHEVRON_LEFT, l.pick("Previous", "Vorheriges"))
                .disabled(place.is_none_or(|(i, _)| i == 1))
                .on_press(|s: &mut App| s.step(false))
                .build(k)
                .key("previous"),
        )
        .child(
            ghost(&glyphs::CHEVRON_RIGHT, l.pick("Next", "Nächstes"))
                .disabled(place.is_none_or(|(i, n)| i == n))
                .on_press(|s: &mut App| s.step(true))
                .build(k)
                .key("next"),
        )
        .child(
            Button::new(if selected { l.pick("Selected", "Ausgewählt") } else { l.pick("Select", "Auswählen") })
                .variant(if selected { ButtonVariant::Contrast } else { ButtonVariant::Neutral })
                .pressed(selected)
                .on_press(move |s: &mut App| s.click(&key, false))
                .build(k)
                .key("viewer-select"),
        );

    let pane = [window.0, (window.1 - BAR).max(1.0)];
    let full = s.full_size();
    let failed = viewer.error.clone().or_else(|| Some(Text::same(full?.error()?)));
    let body = if shot.is_video() {
        note(
            k,
            l.pick(
                "Videos can be downloaded but not played here",
                "Videos lassen sich herunterladen, aber hier nicht abspielen",
            ),
        )
        .child(icon(&PLAY, 64.0).color(k.c.icon_faint))
    } else {
        let sharp = full.and_then(|i| Some((i.pixels().clone(), i.size()?)));
        let rough = || {
            let pixels = s.thumb(shot)?.pixels.clone()?;
            Some((pixels.clone(), extent(&pixels, shot.cover()?.dims)))
        };
        match sharp.clone().or_else(rough) {
            Some((pixels, [w, h])) => {
                let size = [w as f32, h as f32];
                Canvas::new(|s: &mut App| lens(s), size, el().size(size[0], size[1]).pixels(&pixels))
                    .key("photo")
                    .label(shot.name.clone())
                    .min_scale(0.02)
                    .max_scale(4.0)
                    .padding(12.0)
                    .grows(true)
                    .wheel_mode(WheelMode::Zoom)
                    .build(&viewer.zoom, pane)
            }
            None => el().w_full().grow(1.0),
        }
    };
    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .on_secondary_press({
            let key = shot.key.clone();
            move |s: &mut App, point, _| s.show_photo_menu(&key, point)
        })
        .child(body);
    if let Some(e) = failed {
        let sorry = format!("{}: {}", l.pick("No full-size view", "Keine große Ansicht"), e.get(l));
        body = body.child(pill(k).child(text(sorry).font(k.ty.body).color(k.c.danger.fg)));
    } else if full.is_none() && !shot.is_video() {
        let loading =
            text(l.pick("Loading full size", "Große Ansicht wird geladen")).font(k.ty.body).color(k.c.text_muted);
        body = body.child(pill(k).child(Spinner::new().size(14.0).build(k)).child(loading));
    }
    let badge = label(shot).map(|l| pill_at(k, false).child(text(l).font(k.ty.small_medium).color(k.c.text_muted)));
    if let Some(badge) = badge {
        body = body.child(badge);
    }
    col()
        .key("viewer")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(k.c.bg_deep)
        // Nothing below may be clicked through it.
        .on_background_press(|_: &mut App| {})
        .child(bar)
        .child(body)
}

/// The canvas only calls this for events on it, but one can arrive just after closing.
fn lens(s: &mut App) -> &mut rune_kit::ZoomPan {
    match &mut s.viewer {
        Some(v) => &mut v.zoom,
        None => &mut s.idle_zoom,
    }
}

/// The size the full picture will have, turned as its thumbnail is, so nothing jumps when it
/// replaces the thumbnail.
fn extent(thumb: &Pixels, dims: Option<(u32, u32)>) -> [u32; 2] {
    let (tw, th) = thumb.size();
    let (w, h) = dims.unwrap_or((6240, 4160));
    if (tw < th) == (w < h) { [w, h] } else { [h, w] }
}

fn note(k: &rune_kit::Kit, message: &str) -> El {
    super::centred("note").child(text(message).font(k.ty.body).color(k.c.text_muted))
}

fn pill(k: &rune_kit::Kit) -> El {
    pill_at(k, true)
}

fn pill_at(k: &rune_kit::Kit, right: bool) -> El {
    let edge = Some(16.0);
    let (left, right) = if right { (None, edge) } else { (edge, None) };
    row()
        .pin(left, None, right, edge)
        .h(super::scaled(k, 30.0))
        .px(12.0)
        .gap(8.0)
        .radius(super::scaled(k, 30.0) / 2.0)
        .items_center()
        .fill(k.c.layer_02)
}
