//! The settings dialog. Every choice applies and is kept at once.

use rune::{El, Tx, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, SegmentedControl};

use super::download_bar;
use crate::settings::{FontSize, Language, Theme};
use crate::state::{App, Transfer};

const THEMES: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];
const LANGUAGES: [Language; 3] = [Language::System, Language::German, Language::English];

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
    let folder = download_bar::folder(s, k, "settings-folder", busy);
    let format = download_bar::format(s, k, "settings-format", busy);
    let tabs = l.pick(["General", "History"], ["Allgemein", "Verlauf"]);
    let tab = SegmentedControl::new(&tabs, Some(s.settings_history as usize))
        .key("settings-tabs")
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.settings_history = i == 1)
        .build(k);
    let general = rune::col()
        .key("settings-general")
        .w_full()
        .gap(16.0)
        .child(line(k, appearance, theme))
        .child(line(k, font_size, size))
        .child(line(k, language, speak))
        .child(line(k, l.pick("Save photos to", "Fotos speichern in"), folder))
        .child(line(k, l.pick("Files to download", "Dateiformate"), format));
    let history = rune::col()
        .key("settings-history")
        .w_full()
        .gap(16.0)
        .child(text(l.pick(
            "This is the saved list of files on the camera. Clearing it makes Futschi read the card again next time; it does not delete photos.",
            "Dies ist die gespeicherte Dateiliste der Kamera. Beim Leeren liest Futschi die Karte beim nächsten Mal erneut ein; Fotos werden nicht gelöscht.",
        )).font(k.ty.body).color(k.c.text_base))
        .child(
            Button::new(l.pick("Clear", "Leeren"))
                .variant(ButtonVariant::Danger)
                .on_press(|s: &mut App| s.clear_listing())
                .build(k),
        );
    let content = if s.settings_history { history } else { general };
    let body = rune::col().w_full().px(16.0).pb(16.0).gap(16.0).child(tab).child(content);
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
