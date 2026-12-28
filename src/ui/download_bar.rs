//! Where photos go, what is selected, and how a download is doing.

use rune::{Cursor, El, FileDialogOptions, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Progress as Bar, SegmentedControl, glyphs};

use crate::camera::worker::End;
use crate::lang::{Lang, Text};
use crate::model::Format;
use crate::state::{App, Link, Progress, Transfer};

const FORMATS: [Format; 3] = [Format::Both, Format::Jpeg, Format::Raw];

pub fn view(s: &App, k: &Kit, width: f32) -> El {
    let bar = row().key("download-bar").w_full().h(68.0).px(16.0).gap(16.0).items_center();
    let l = s.lang();
    let bar = match &s.transfer {
        Transfer::Running(p) => running(bar, k, l, p),
        Transfer::Finished(p, end) => finished(bar, k, l, p, end),
        Transfer::Idle => idle(bar, s, k, super::narrow(k, width)),
    };
    col().w_full().child(el().w_full().h(1.0).fill(k.c.border_muted)).child(bar)
}

fn idle(bar: El, s: &App, k: &Kit, narrow: bool) -> El {
    let (plan, l) = (s.plan(), s.lang());
    // The folder gives way first; what is about to happen matters more.
    let mut summary = col().grow(1.0).min_w(if plan.shots > 0 { 210.0 } else { 0.0 }).items_end().gap(1.0);
    if let Some(notice) = &s.notice {
        summary = summary.child(line(k, notice.get(l), k.c.danger.fg));
    } else if plan.shots > 0 {
        let head = format!("{} {} · {}", l.number(plan.shots), l.pick("selected", "ausgewählt"), l.bytes(plan.bytes));
        summary = summary.child(text(head).font(k.ty.body_medium).color(k.c.text_base).truncate());
        let mut notes = vec![l.files(plan.files)];
        if s.link == Link::Reading {
            let wait =
                l.pick("Ready to download once the card is read", "Herunterladen geht, sobald die Karte gelesen ist");
            notes = vec![wait.into()];
        }
        if plan.present > 0 {
            notes.push(format!("{} {}", l.number(plan.present), l.pick("already there", "schon vorhanden")));
        }
        if plan.lacking > 0 {
            let format = if s.format == Format::Raw { "RAW" } else { "JPEG" };
            let n = l.number(plan.lacking);
            notes.push(l.pick(format!("{n} without {format} skipped"), format!("{n} ohne {format} übersprungen")));
        }
        summary = summary.child(line(k, &notes.join(" · "), k.c.text_faint));
    } else if !s.shots.is_empty() {
        let hint =
            l.pick("Click photos to select them, double-click to view", "Klick wählt aus, Doppelklick zeigt groß");
        summary = summary.child(line(k, hint, k.c.text_faint));
    }
    let mut bar = bar.child(folder(s, k, "folder", false));
    // The settings have it too.
    if !narrow {
        bar = bar.child(format(s, k, "format", false));
    }
    bar.child(summary).child(
        Button::new(l.pick("Download", "Herunterladen"))
            .variant(ButtonVariant::Contrast)
            .control_size(rune_kit::ControlSize::Large)
            .disabled(!s.can_download())
            .on_press(|s: &mut App| s.download())
            .build(k)
            .key("download"),
    )
}

/// Shows the target folder; pressing it chooses another.
pub fn folder(s: &App, k: &Kit, key: &str, disabled: bool) -> El {
    let l = s.lang();
    row()
        .key(key)
        .h(super::scaled(k, 36.0))
        .min_w(0.0)
        .max_w(340.0)
        .shrink()
        .px(10.0)
        .gap(8.0)
        .items_center()
        .radius(k.radius.md)
        .border(1.0, k.c.border_base)
        .hover_fill(k.c.hover)
        .cursor(Cursor::Pointer)
        .help(l.pick("Choose where photos are saved", "Wählen, wo Fotos gespeichert werden"))
        .on_press(choose_folder)
        .label(l.pick("Target folder", "Zielordner"))
        .disabled(disabled)
        .child(icon(&glyphs::FOLDER, 16.0).color(k.c.icon_muted))
        .child(text(s.folder_name()).font(k.ty.body_medium).color(k.c.text_base).truncate_head())
}

pub fn format(s: &App, k: &Kit, key: &str, disabled: bool) -> El {
    SegmentedControl::new(&["RAW + JPEG", "JPEG", "RAW"], FORMATS.iter().position(|f| *f == s.format))
        .key(key)
        .label(s.lang().pick("Files to download", "Dateiformate"))
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.set_format(FORMATS[i]))
        .build(k)
        .disabled(disabled)
}

fn choose_folder(s: &mut App, tx: &mut Tx) {
    let title = s.lang().pick("Save photos to", "Fotos speichern in").into();
    let options = FileDialogOptions { title, directory: Some(s.target.clone()), ..Default::default() };
    tx.open_folder(options, |s: &mut App, answer, _| match answer {
        Ok(Some(dir)) => s.set_target(dir),
        Ok(None) => {}
        Err(e) => {
            let reason = Text::same(e);
            s.notice =
                Some(Text::because("The folder dialog could not open", "Die Ordnerauswahl kann nicht öffnen", reason));
        }
    });
}

fn running(bar: El, k: &Kit, l: Lang, p: &Progress) -> El {
    let mut detail = format!("{} {} {}", l.bytes(p.total_done()), l.pick("of", "von"), l.bytes(p.bytes));
    if let Some(rate) = p.rate() {
        let left = (p.bytes.saturating_sub(p.total_done()) as f64 / rate).ceil() as u64;
        let (rate, left) = (l.bytes(rate as u64), duration(left));
        detail += &l.pick(format!(" · {rate}/s · {left} left"), format!(" · {rate}/s · noch {left}"));
    }
    let name = p.current.as_ref().map(|(n, _)| n.as_str()).unwrap_or_default();
    let (number, all) = (l.number((p.files_done + 1).min(p.files)), l.number(p.files));
    let head = l.pick(format!("Downloading {number} of {all}  {name}"), format!("Datei {number} von {all}  {name}"));
    let lines = row()
        .w_full()
        .justify_between()
        .gap(16.0)
        .child(text(head).font(k.ty.body_medium).color(k.c.text_base).truncate())
        .child(text(detail).font(k.ty.body).color(k.c.text_muted));
    let progress = Bar::new(Some(p.fraction()))
        .color(k.c.border_focus)
        .height(5.0)
        .build(k)
        .label(l.pick("Download", "Herunterladen"));
    bar.child(col().grow(1.0).min_w(0.0).gap(9.0).child(lines).child(progress)).child(
        Button::new(if p.cancelling() {
            l.pick("Stopping…", "Wird beendet…")
        } else {
            l.pick("Cancel", "Abbrechen")
        })
        .variant(ButtonVariant::Neutral)
        .disabled(p.cancelling())
        .on_press(|s: &mut App| s.cancel())
        .build(k)
        .key("cancel"),
    )
}

fn finished(bar: El, k: &Kit, l: Lang, p: &Progress, end: &End) -> El {
    let saved = format!("{} {}", l.files(p.saved), l.pick("saved", "gespeichert"));
    let rest = format!("{saved}. {}", l.pick("The rest is still selected.", "Der Rest bleibt ausgewählt."));
    let failed = |(name, e): &(String, Text)| format!("{name}: {}", e.get(l));
    let (good, head, detail) = match end {
        End::Refused(reason) => {
            (false, l.pick("Nothing was downloaded", "Nichts heruntergeladen").into(), reason.get(l).into())
        }
        End::Lost => (false, l.pick("The camera was disconnected", "Verbindung zur Kamera getrennt").into(), rest),
        End::Cancelled => (true, l.pick("Download stopped", "Herunterladen beendet").into(), rest),
        End::Complete if p.failed.is_empty() => (true, saved, l.bytes(p.bytes_done)),
        End::Complete => {
            let some: Vec<_> = p.failed.iter().take(2).map(failed).collect();
            let more = p.failed.len().saturating_sub(2);
            let more = match more {
                0 => String::new(),
                n => l.pick(format!(" and {n} more"), format!(" und {n} weitere")),
            };
            let head = format!("{saved}, {} {}", p.failed.len(), l.pick("failed", "fehlgeschlagen"));
            (false, head, format!("{}{more}", some.join(", ")))
        }
    };
    let (glyph, color) =
        if good { (&glyphs::CIRCLE_CHECK, k.c.success.icon) } else { (&glyphs::WARNING, k.c.danger.icon) };
    let all: Vec<_> = p.failed.iter().map(failed).collect();
    let mut report = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(text(head).font(k.ty.body_medium).color(k.c.text_base).truncate())
        .child(line(k, &detail, k.c.text_muted));
    if all.len() > 2 {
        report = report.help(all.join("\n"));
    }
    bar.child(icon(glyph, 22.0).color(color))
        .child(report)
        .child(
            Button::new(l.pick("Open folder", "Ordner öffnen"))
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut App, tx: &mut Tx| s.launch(s.target.clone(), tx))
                .build(k)
                .key("open-folder"),
        )
        .child(
            IconButton::new(&glyphs::CLOSE)
                .variant(IconButtonVariant::Ghost)
                .label(l.pick("Close", "Schließen"))
                .on_press(|s: &mut App| s.dismiss())
                .build(k)
                .key("dismiss"),
        )
}

fn line(k: &Kit, s: &str, color: rune::Color) -> El {
    text(s).font(k.ty.body).color(color).truncate()
}

fn duration(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs.div_ceil(60)),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}
