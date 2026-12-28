//! German and English. Every text is written in both, side by side, where it is used.

use std::io;

use crate::model::Date;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// The first of the desktop's `languages` (such as `de-AT`) that the app speaks, or English.
    pub fn preferred(languages: &[String]) -> Lang {
        let spoken = languages.iter().find_map(|l| match l.split(['-', '_']).next()? {
            "de" => Some(Lang::De),
            "en" => Some(Lang::En),
            _ => None,
        });
        spoken.unwrap_or_default()
    }

    pub fn pick<T>(self, en: T, de: T) -> T {
        match self {
            Lang::En => en,
            Lang::De => de,
        }
    }

    /// `3,244`.
    pub fn number(self, n: usize) -> String {
        let digits = n.to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(self.pick(',', '.'));
            }
            out.push(c);
        }
        out
    }

    /// `12.1 MB`, in decimal units as file managers show them.
    pub fn bytes(self, n: u64) -> String {
        let n = n as f64;
        let text = match n {
            n if n >= 1e9 => format!("{:.1} GB", n / 1e9),
            n if n >= 1e6 => format!("{:.1} MB", n / 1e6),
            n => format!("{:.0} KB", (n / 1e3).ceil()),
        };
        self.pick(text.clone(), text.replace('.', ","))
    }

    /// `1 file`, `12 files`.
    pub fn files(self, n: usize) -> String {
        let name = if n == 1 { self.pick("file", "Datei") } else { self.pick("files", "Dateien") };
        format!("{} {name}", self.number(n))
    }

    /// `Monday, 24 August 2020`.
    pub fn date(self, date: Date) -> String {
        const DAYS: [(&str, &str); 7] = [
            ("Sunday", "Sonntag"),
            ("Monday", "Montag"),
            ("Tuesday", "Dienstag"),
            ("Wednesday", "Mittwoch"),
            ("Thursday", "Donnerstag"),
            ("Friday", "Freitag"),
            ("Saturday", "Samstag"),
        ];
        const MONTHS: [(&str, &str); 12] = [
            ("January", "Januar"),
            ("February", "Februar"),
            ("March", "März"),
            ("April", "April"),
            ("May", "Mai"),
            ("June", "Juni"),
            ("July", "Juli"),
            ("August", "August"),
            ("September", "September"),
            ("October", "Oktober"),
            ("November", "November"),
            ("December", "Dezember"),
        ];
        let weekday = DAYS[date.weekday as usize % 7];
        let month = MONTHS[(date.month as usize).clamp(1, 12) - 1];
        let (weekday, month) = (self.pick(weekday.0, weekday.1), self.pick(month.0, month.1));
        format!("{weekday}, {}{} {month} {}", date.day, self.pick("", "."), date.year)
    }
}

/// A message made where the language isn't known, such as on the camera's thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    en: String,
    de: String,
}

impl Text {
    pub fn new(en: impl Into<String>, de: impl Into<String>) -> Text {
        Text { en: en.into(), de: de.into() }
    }

    /// From something that only speaks English.
    pub fn same(text: impl std::fmt::Display) -> Text {
        Text::new(text.to_string(), text.to_string())
    }

    pub fn get(&self, lang: Lang) -> &str {
        lang.pick(&self.en, &self.de)
    }

    /// Puts what was being done in front of the reason.
    pub fn because(en: &str, de: &str, reason: impl Into<Text>) -> Text {
        let reason = reason.into();
        Text::new(format!("{en}: {}", reason.en), format!("{de}: {}", reason.de))
    }
}

impl From<io::Error> for Text {
    fn from(e: io::Error) -> Text {
        let de = match e.kind() {
            io::ErrorKind::PermissionDenied => "Zugriff verweigert",
            io::ErrorKind::NotFound => "Datei oder Ordner nicht gefunden",
            io::ErrorKind::AlreadyExists => "Die Datei gibt es schon",
            io::ErrorKind::StorageFull => "Der Datenträger ist voll",
            io::ErrorKind::ReadOnlyFilesystem => "Der Datenträger ist schreibgeschützt",
            _ => return Text::same(e),
        };
        Text::new(e.to_string(), de)
    }
}

impl From<rune::OpenPathError> for Text {
    fn from(e: rune::OpenPathError) -> Text {
        Text::same(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_known_language_counts() {
        let of = |tags: &[&str]| Lang::preferred(&tags.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["de-AT", "en-US"]), Lang::De);
        assert_eq!(of(&["fr-FR", "en-GB", "de-DE"]), Lang::En);
        assert_eq!(of(&["fr-FR", "de"]), Lang::De);
        assert_eq!(of(&["fr-FR"]), Lang::En);
        assert_eq!(of(&[]), Lang::En);
    }

    #[test]
    fn numbers_and_dates_follow_the_language() {
        assert_eq!([0, 999, 1000, 1234567].map(|n| Lang::En.number(n)), ["0", "999", "1,000", "1,234,567"]);
        assert_eq!(Lang::De.number(1234567), "1.234.567");
        assert_eq!([1, 12_100_000, 3_200_000_000].map(|n| Lang::En.bytes(n)), ["1 KB", "12.1 MB", "3.2 GB"]);
        assert_eq!(Lang::De.bytes(12_100_000), "12,1 MB");
        assert_eq!([1, 2].map(|n| Lang::De.files(n)), ["1 Datei", "2 Dateien"]);
        let date = Date { year: 2020, month: 3, day: 24, weekday: 2 };
        assert_eq!(Lang::En.date(date), "Tuesday, 24 March 2020");
        assert_eq!(Lang::De.date(date), "Dienstag, 24. März 2020");
    }
}
