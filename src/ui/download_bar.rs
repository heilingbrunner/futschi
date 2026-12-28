//! Where photos go, what is selected, and how a download is doing.

use rune::{Cursor, El, FileDialogOptions, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Progress as Bar, SegmentedControl, glyphs};

use super::toolbar::grouped;
use crate::camera::worker::End;
use crate::model::{self, Format};
use crate::state::{App, Link, Progress, Transfer};

const FORMATS: [Format; 3] = [Format::Both, Format::Jpeg, Format::Raw];

pub fn view(s: &App, k: &Kit) -> El {
    let bar = row().key("download-bar").w_full().h(68.0).px(16.0).gap(16.0).items_center();
    let bar = match &s.transfer {
        Transfer::Running(p) => running(bar, k, p),
        Transfer::Finished(p, end) => finished(bar, k, p, end),
        Transfer::Idle => idle(bar, s, k),
    };
    col().w_full().child(el().w_full().h(1.0).fill(k.c.border_muted)).child(bar)
}

fn idle(bar: El, s: &App, k: &Kit) -> El {
    let plan = s.plan();
    // The folder gives way first; what is about to happen matters more.
    let mut summary = col().grow(1.0).min_w(if plan.shots > 0 { 210.0 } else { 0.0 }).items_end().gap(1.0);
    if let Some(notice) = &s.notice {
        summary = summary.child(line(k, notice, k.c.danger.fg));
    } else if plan.shots > 0 {
        let head = format!("{} selected · {}", grouped(plan.shots), model::bytes(plan.bytes));
        summary = summary.child(text(head).font(k.ty.body_medium).color(k.c.text_base).truncate());
        let mut notes = vec![files(plan.files)];
        if s.link == Link::Reading {
            notes = vec!["Ready to download once the card is read".into()];
        }
        if plan.present > 0 {
            notes.push(format!("{} already there", grouped(plan.present)));
        }
        if plan.lacking > 0 {
            let format = if s.format == Format::Raw { "RAW" } else { "JPEG" };
            notes.push(format!("{} without {format} skipped", grouped(plan.lacking)));
        }
        summary = summary.child(line(k, &notes.join(" · "), k.c.text_faint));
    } else if !s.shots.is_empty() {
        summary = summary.child(line(k, "Click photos to select them, double-click to view", k.c.text_faint));
    }
    bar.child(folder(s, k, "folder", false)).child(format(s, k, "format", false)).child(summary).child(
        Button::new("Download")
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
    row()
        .key(key)
        .h(36.0)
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
        .help("Choose where photos are saved")
        .on_press(choose_folder)
        .label("Target folder")
        .disabled(disabled)
        .child(icon(&glyphs::FOLDER, 16.0).color(k.c.icon_muted))
        .child(text(s.folder_name()).font(k.ty.body_medium).color(k.c.text_base).truncate_head())
}

pub fn format(s: &App, k: &Kit, key: &str, disabled: bool) -> El {
    SegmentedControl::new(&["RAW + JPEG", "JPEG", "RAW"], FORMATS.iter().position(|f| *f == s.format))
        .key(key)
        .label("Files to download")
        .fit()
        .on_pick(|s: &mut App, i, _: &mut Tx| s.set_format(FORMATS[i]))
        .build(k)
        .disabled(disabled)
}

fn choose_folder(s: &mut App, tx: &mut Tx) {
    let options =
        FileDialogOptions { title: "Save photos to".into(), directory: Some(s.target.clone()), ..Default::default() };
    tx.open_folder(options, |s: &mut App, answer, _| match answer {
        Ok(Some(dir)) => s.set_target(dir),
        Ok(None) => {}
        Err(e) => s.notice = Some(format!("The folder dialog could not open: {e}")),
    });
}

fn running(bar: El, k: &Kit, p: &Progress) -> El {
    let mut detail = format!("{} of {}", model::bytes(p.total_done()), model::bytes(p.bytes));
    if let Some(rate) = p.rate() {
        let left = (p.bytes.saturating_sub(p.total_done()) as f64 / rate).ceil() as u64;
        detail += &format!(" · {}/s · {} left", model::bytes(rate as u64), duration(left));
    }
    let name = p.current.as_ref().map(|(n, _)| n.as_str()).unwrap_or_default();
    let number = (p.files_done + 1).min(p.files);
    let head = format!("Downloading {} of {}  {name}", grouped(number), grouped(p.files));
    let lines = row()
        .w_full()
        .justify_between()
        .gap(16.0)
        .child(text(head).font(k.ty.body_medium).color(k.c.text_base).truncate())
        .child(text(detail).font(k.ty.body).color(k.c.text_muted));
    let progress = Bar::new(Some(p.fraction())).color(k.c.border_focus).height(5.0).build(k).label("Download");
    bar.child(col().grow(1.0).min_w(0.0).gap(9.0).child(lines).child(progress)).child(
        Button::new(if p.cancelling() { "Stopping…" } else { "Cancel" })
            .variant(ButtonVariant::Neutral)
            .disabled(p.cancelling())
            .on_press(|s: &mut App| s.cancel())
            .build(k)
            .key("cancel"),
    )
}

fn finished(bar: El, k: &Kit, p: &Progress, end: &End) -> El {
    let saved = format!("{} saved", files(p.saved));
    let (good, head, detail) = match end {
        End::Refused(reason) => (false, "Nothing was downloaded".into(), reason.clone()),
        End::Lost => (false, "The camera was disconnected".into(), format!("{saved}. The rest is still selected.")),
        End::Cancelled => (true, "Download stopped".into(), format!("{saved}. The rest is still selected.")),
        End::Complete if p.failed.is_empty() => (true, saved, model::bytes(p.bytes_done)),
        End::Complete => {
            let some: Vec<_> = p.failed.iter().take(2).map(|(name, e)| format!("{name}: {e}")).collect();
            let more = p.failed.len().saturating_sub(2);
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            let head = format!("{saved}, {} failed", p.failed.len());
            (false, head, format!("{}{more}", some.join(", ")))
        }
    };
    let (glyph, color) =
        if good { (&glyphs::CIRCLE_CHECK, k.c.success.icon) } else { (&glyphs::WARNING, k.c.danger.icon) };
    let all: Vec<_> = p.failed.iter().map(|(name, e)| format!("{name}: {e}")).collect();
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
            Button::new("Open folder")
                .variant(ButtonVariant::Neutral)
                .on_press(|s: &mut App, tx: &mut Tx| {
                    if let Err(e) = tx.open_path(&s.target) {
                        s.dismiss();
                        s.notice = Some(format!("The folder could not be opened: {e}"));
                    }
                })
                .build(k)
                .key("open-folder"),
        )
        .child(
            IconButton::new(&glyphs::CLOSE)
                .variant(IconButtonVariant::Ghost)
                .label("Close")
                .on_press(|s: &mut App| s.dismiss())
                .build(k)
                .key("dismiss"),
        )
}

fn line(k: &Kit, s: &str, color: rune::Color) -> El {
    text(s).font(k.ty.body).color(color).truncate()
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".into() } else { format!("{} files", grouped(n)) }
}

fn duration(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs.div_ceil(60)),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}
