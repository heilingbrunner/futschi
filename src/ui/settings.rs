//! The settings dialog. Every choice applies and is kept at once.

use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, SegmentedControl};

use super::download_bar;
use crate::settings::{DownloadOrder, FontSize, Language, SlideshowInterval, Theme};
use crate::state::{App, Transfer};

const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];
const LANGUAGES: [Language; 3] = [Language::System, Language::German, Language::English];
const DOWNLOAD_ORDERS: [DownloadOrder; 2] = [DownloadOrder::Oldest, DownloadOrder::Newest];

pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    // What a running download uses must not change under it.
    let busy = matches!(s.transfer, Transfer::Running(_));
    let l = s.lang();
    let (appearance, language) = (l.pick("Appearance", "Darstellung"), l.pick("Language", "Sprache"));
    let themes = ["System", l.pick("Light", "Hell"), l.pick("Dark", "Dunkel")];
    let theme = SegmentedControl::new(&themes, THEMES.iter().position(|t| *t == s.theme))
        .key("theme")
        .label(appearance)
        .fit()
        .on_pick(|s: &mut App, i, tx: &mut Tx| s.set_theme(THEMES[i], tx))
        .build(k);
    // Each language in its own words, to be found by those who can't read the other.
    let languages = ["System", "Deutsch", "English"];
    let speak = SegmentedControl::new(&languages, LANGUAGES.iter().position(|t| *t == s.language))
        .key("language")
        .label(language)
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.set_language(LANGUAGES[i]))
        .build(k);
    let font_size = l.pick("Font size", "Schriftgröße");
    let sizes = l.pick(["Small", "Normal", "Large", "Extra large"], ["Klein", "Normal", "Groß", "Sehr groß"]);
    let size = SegmentedControl::new(&sizes, FontSize::ALL.iter().position(|f| *f == s.font_size))
        .key("font-size")
        .label(font_size)
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.set_font_size(FontSize::ALL[i]))
        .build(k);
    let format = download_bar::format(s, k, "settings-format", busy);
    let orders = l.pick(["Oldest first", "Newest first"], ["Älteste zuerst", "Neueste zuerst"]);
    let order = SegmentedControl::new(&orders, DOWNLOAD_ORDERS.iter().position(|order| *order == s.download_order))
        .key("download-order")
        .label(l.pick("Download order", "Reihenfolge"))
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.set_download_order(DOWNLOAD_ORDERS[i]))
        .build(k)
        .disabled(busy);
    let intervals =
        SlideshowInterval::ALL.map(|interval| format!("{} {}", interval.seconds(), l.pick("seconds", "Sekunden")));
    let interval =
        SegmentedControl::new(&intervals, SlideshowInterval::ALL.iter().position(|i| *i == s.slideshow_interval))
            .key("slideshow-interval")
            .label(l.pick("Slideshow interval", "Diashow-Intervall"))
            .fit()
            .on_pick(|s: &mut App, i, _: &mut Tx| s.set_slideshow_interval(SlideshowInterval::ALL[i]))
            .build(k);
    let clear_cache = Button::new(l.pick("Clear thumbnail cache", "Vorschaubild-Cache löschen"))
        .variant(ButtonVariant::Neutral)
        .on_press(|s: &mut App| s.clear_cache())
        .build(k)
        .key("clear-cache");
    let body = rune::col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(16.0)
        .child(line(k, appearance, theme))
        .child(line(k, font_size, size))
        .child(line(k, language, speak))
        .child(line(k, l.pick("Files to download", "Dateiformate"), format))
        .child(line(k, l.pick("Download order", "Reihenfolge"), order))
        .child(line(k, l.pick("Slideshow interval", "Diashow-Intervall"), interval))
        .child(line(k, l.pick("Disk space", "Speicherplatz"), clear_cache));
    Dialog::new("settings", l.pick("Settings", "Einstellungen"))
        .close_label(l.pick("Close", "Schließen"))
        .width(super::scaled(k, 520.0))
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
