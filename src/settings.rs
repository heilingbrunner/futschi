//! What the app remembers between runs.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::lang::Lang;
use crate::model::Format;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    /// `system` is whether the desktop is dark.
    pub fn is_dark(self, system: bool) -> bool {
        match self {
            Theme::System => system,
            Theme::Light => false,
            Theme::Dark => true,
        }
    }

    /// For what the desktop draws, such as the title bar.
    pub fn scheme(self) -> rune::ColorScheme {
        match self {
            Theme::System => rune::ColorScheme::System,
            Theme::Light => rune::ColorScheme::Light,
            Theme::Dark => rune::ColorScheme::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    System,
    German,
    English,
}

impl Language {
    /// `system` is what the desktop speaks.
    pub fn lang(self, system: Lang) -> Lang {
        match self {
            Language::System => system,
            Language::German => Lang::De,
            Language::English => Lang::En,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontSize {
    Small,
    #[default]
    Normal,
    Large,
    Huge,
}

impl FontSize {
    pub const ALL: [FontSize; 4] = [FontSize::Small, FontSize::Normal, FontSize::Large, FontSize::Huge];

    /// How much larger than normal.
    pub fn scale(self) -> f32 {
        match self {
            FontSize::Small => 0.9,
            FontSize::Normal => 1.0,
            FontSize::Large => 1.15,
            FontSize::Huge => 1.3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadOrder {
    #[default]
    Oldest,
    Newest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SlideshowInterval {
    Three,
    #[default]
    Five,
    Ten,
    Thirty,
}

impl SlideshowInterval {
    pub const ALL: [SlideshowInterval; 4] =
        [SlideshowInterval::Three, SlideshowInterval::Five, SlideshowInterval::Ten, SlideshowInterval::Thirty];

    pub fn seconds(self) -> u64 {
        match self {
            SlideshowInterval::Three => 3,
            SlideshowInterval::Five => 5,
            SlideshowInterval::Ten => 10,
            SlideshowInterval::Thirty => 30,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub target: Option<PathBuf>,
    pub format: Format,
    pub theme: Theme,
    pub language: Language,
    pub font_size: FontSize,
    pub download_order: DownloadOrder,
    pub slideshow_interval: SlideshowInterval,
}

impl Settings {
    pub fn path() -> PathBuf {
        crate::platform::config_dir().join("settings.json")
    }

    /// Missing or unreadable settings are the defaults.
    pub fn load(path: &Path) -> Settings {
        fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension("json.new");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::fake::TempDir;

    #[test]
    fn round_trips_and_survives_garbage() {
        let dir = TempDir::new();
        let path = dir.join("a/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings {
            target: Some("/photos".into()),
            format: Format::Raw,
            theme: Theme::Dark,
            language: Language::German,
            font_size: FontSize::Large,
            download_order: DownloadOrder::Newest,
            slideshow_interval: SlideshowInterval::Thirty,
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        // From before there were themes, languages and font sizes.
        fs::write(&path, br#"{"target": "/photos", "format": "raw"}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings { target: s.target, format: s.format, ..Settings::default() });
        fs::write(&path, b"{ nope").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
