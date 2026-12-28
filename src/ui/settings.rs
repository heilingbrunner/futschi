//! The settings dialog. Every choice applies and is kept at once.

use rune::{El, Tx, row, text};
use rune_kit::{Dialog, Kit, SegmentedControl};

use super::download_bar;
use crate::settings::Theme;
use crate::state::{App, Transfer};

const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    // What a running download uses must not change under it.
    let busy = matches!(s.transfer, Transfer::Running(_));
    let theme = SegmentedControl::new(&["System", "Light", "Dark"], THEMES.iter().position(|t| *t == s.theme))
        .key("theme")
        .label("Appearance")
        .fit()
        .on_pick(|s: &mut App, i, tx: &mut Tx| s.set_theme(THEMES[i], tx))
        .build(k);
    let body = rune::col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(16.0)
        .child(line(k, "Appearance", theme))
        .child(line(k, "Save photos to", download_bar::folder(s, k, "settings-folder", busy)))
        .child(line(k, "Files to download", download_bar::format(s, k, "settings-format", busy)));
    Dialog::new("settings", "Settings")
        .width(520.0)
        .fit()
        .open(s.settings_open)
        .focus_return("settings-button")
        .on_close(|s: &mut App| s.settings_open = false)
        .child(body)
        .build(k, layer);
}

fn line(k: &Kit, name: &str, control: El) -> El {
    row()
        .w_full()
        .min_h(36.0)
        .gap(16.0)
        .items_center()
        .justify_between()
        .child(text(name).font(k.ty.body).color(k.c.text_base))
        .child(control)
}
