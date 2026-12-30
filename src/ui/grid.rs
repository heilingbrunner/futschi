//! The photos, in one section per day.

use rune::{Cursor, El, GridSection, GridSectionItem, ScrollSpec, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::{Kit, ScrollBar, glyphs};

use super::{PLAY, scaled};
use crate::model::{self, Shot};
use crate::state::App;

const MARGIN: f32 = 16.0;
const GAP: f32 = 10.0;
/// Thumbnails are 160 pixels wide; much larger tiles only blur them.
const TILE: f32 = 184.0;
const CAPTION: f32 = 24.0;
const HEADER: f32 = 44.0;

/// Columns, and the tile width that makes them fill the window.
fn layout(width: f32) -> (usize, f32) {
    let room = (width - 2.0 * MARGIN).max(TILE);
    let columns = ((room + GAP) / (TILE + GAP)).floor().max(1.0);
    // Rounded down, so a fraction of a point can't push the last column out.
    (columns as usize, ((room - GAP * (columns - 1.0)) / columns).floor())
}

pub fn view(s: &App, k: &'static Kit, width: f32) -> El {
    if s.days.is_empty() {
        return super::nothing_matches(k, s.lang());
    }
    let (columns, w) = layout(width);
    s.columns.set(columns);
    let h = (w * 0.74).round() + scaled(k, CAPTION);
    let sections = s.days.iter().map(|d| GridSection::new(d.shots.len()).header_height(HEADER).sticky());
    let grid = col()
        .key("photos")
        .w_full()
        .gap(GAP)
        .virtual_grid_cols(columns)
        .virtual_rows_version(s.version)
        .virtual_grid_sections(
            sections,
            (w, h),
            |s: &App, item| match item {
                GridSectionItem::Header(d) => {
                    let date = s.days[d].date;
                    format!("day-{}-{}-{}", date.year, date.month, date.day).into()
                }
                GridSectionItem::Tile { section, index } => s.shots[s.days[section].shots[index]].key.as_str().into(),
            },
            move |s: &App, item| match item {
                GridSectionItem::Header(d) => header(s, k, d),
                GridSectionItem::Tile { section, index } => tile(s, k, &s.shots[s.days[section].shots[index]], w, h),
            },
        )
        .on_visible_rows_detail(|s: &mut App, rows| {
            s.scrolled(rows.overlapping);
            false
        });
    col()
        .key("scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(MARGIN)
        .scroll(ScrollSpec { stick_bottom: false })
        .scroll_margin(HEADER + GAP)
        .child(grid)
        .scroll_bar(k)
}

fn header(s: &App, k: &Kit, d: usize) -> El {
    let (day, l) = (&s.days[d], s.lang());
    let chosen = day.shots.iter().filter(|&&i| s.selected.contains(&s.shots[i].key)).count();
    let all = chosen == day.shots.len();
    let count = match chosen {
        0 => day.shots.len().to_string(),
        n => format!("{n} {} {} {}", l.pick("of", "von"), day.shots.len(), l.pick("selected", "ausgewählt")),
    };
    let toggle = if all { l.pick("Deselect day", "Tag abwählen") } else { l.pick("Select day", "Tag auswählen") };
    row()
        .w_full()
        .h(HEADER)
        .items_center()
        .gap(10.0)
        .fill(k.c.bg_base)
        .child(text(l.date(day.date)).font(k.ty.body_medium).color(k.c.text_base))
        .child(text(count).font(k.ty.body).color(k.c.text_faint))
        .child(el().grow(1.0))
        .child(
            el().px(8.0)
                .py(4.0)
                .radius(k.radius.sm)
                .hover_fill(k.c.hover)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| s.toggle_day(d))
                .child(text(toggle).font(k.ty.ui_medium).color(k.c.text_accent)),
        )
}

fn tile(s: &App, k: &Kit, shot: &Shot, w: f32, h: f32) -> El {
    let selected = s.selected.contains(&shot.key);
    let current = s.cursor.as_ref() == Some(&shot.key);
    let (click, open) = (shot.key.clone(), shot.key.clone());
    let room = (w - 16.0, h - scaled(k, CAPTION) - 14.0);

    let mut frame =
        el().w_full().h(h - scaled(k, CAPTION)).center().child(picture(s, k, shot, room)).child(mark(k, selected));
    if s.downloaded.contains(&shot.key) {
        let badge = row()
            .pin(Some(8.0), None, None, Some(8.0))
            .size(20.0, 20.0)
            .radius(10.0)
            .center()
            .fill(k.c.success.icon)
            .help(s.lang().pick("Already in the target folder", "Schon im Zielordner"))
            .child(icon(&glyphs::CHECK_SMALL, 16.0).color(k.c.white));
        frame = frame.child(badge);
    }
    if let Some(label) = label(shot) {
        let badge = row()
            .pin(None, None, Some(8.0), Some(8.0))
            .h(scaled(k, 18.0))
            .px(6.0)
            .radius(5.0)
            .items_center()
            .fill(rune::Color { a: 0.62, ..rune::Color::BLACK })
            .child(text(label).font(k.ty.small_medium).color(rune::Color::WHITE));
        frame = frame.child(badge);
    }
    let caption = row()
        .w_full()
        .h(scaled(k, CAPTION))
        .px(9.0)
        .items_center()
        .justify_between()
        .child(text(shot.name.clone()).font(k.ty.small).color(k.c.text_muted))
        .child(text(model::clock(shot.time)).font(k.ty.small).color(k.c.text_faint));

    let mut tile = col()
        .size(w, h)
        .radius(k.radius.lg)
        .fill(if selected { k.c.info.bg } else { k.c.layer_01 })
        .hover(k.c.hover)
        .hover_group()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut App, tx: &mut Tx| s.click(&click, tx.mods().shift))
        .on_double_press(move |s: &mut App| s.open(&open))
        .on_secondary_press({
            let key = shot.key.clone();
            move |s: &mut App, point, _| s.show_photo_menu(&key, point)
        })
        // After on_press, which would make it a button.
        .role("gridcell")
        .label(shot.name.clone())
        .a11y_selected(selected)
        .focusable(false)
        .child(frame)
        .child(caption);
    if selected {
        tile = tile.border(2.0, k.c.border_focus);
    } else if current {
        tile = tile.border(1.0, k.c.border_strong);
    }
    tile
}

fn picture(s: &App, k: &Kit, shot: &Shot, room: (f32, f32)) -> El {
    let blank = |fill| el().size(room.0, room.1).radius(4.0).center().fill(fill);
    if shot.is_video() {
        return blank(k.c.layer_03).child(icon(&PLAY, 34.0).color(k.c.icon_muted));
    }
    match s.thumb(shot) {
        Some(thumb) => match &thumb.pixels {
            Some(p) => el().size(room.0, room.1).radius(4.0).pixels_fit(p, SurfaceFit::Fit),
            None => blank(k.c.layer_02).child(icon(&glyphs::FILE_IMAGE, 24.0).color(k.c.icon_faint)),
        },
        None => blank(k.c.layer_02),
    }
}

/// The selection circle: filled when selected, otherwise only there under the pointer.
fn mark(k: &Kit, selected: bool) -> El {
    let circle = row().absolute(8.0, 8.0).size(22.0, 22.0).radius(11.0).center();
    if selected {
        circle.fill(k.c.border_focus).child(icon(&glyphs::CHECK_SMALL, 18.0).color(k.c.white))
    } else {
        circle
            .fill(rune::Color { a: 0.35, ..rune::Color::BLACK })
            .border(1.5, rune::Color::WHITE)
            .group_opacity(0.0, 1.0)
    }
}

pub fn label(shot: &Shot) -> Option<&'static str> {
    match (&shot.jpeg, &shot.raw, &shot.video) {
        (_, _, Some(_)) => Some("VIDEO"),
        (Some(_), Some(_), _) => Some("RAW+JPEG"),
        (None, Some(_), _) => Some("RAW"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_fill_any_width() {
        for width in 200..3000 {
            let (columns, w) = layout(width as f32);
            let used = columns as f32 * w + (columns - 1) as f32 * GAP;
            let room = (width as f32 - 2.0 * MARGIN).max(TILE);
            assert!(used <= room && room - used < columns as f32, "{width}: {used} of {room}");
        }
    }
}
