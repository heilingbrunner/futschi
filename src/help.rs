//! The manual: `help.en.md` and `help.de.md` are built in and shown as a web page.

use std::path::{Path, PathBuf};
use std::{fs, io};

use pulldown_cmark::{Options, Parser, html};

use crate::lang::Lang;
use crate::settings::Theme;

const ENGLISH: &str = include_str!("../help.en.md");
const GERMAN: &str = include_str!("../help.de.md");
const STYLE: &str = include_str!("help.css");
/// From Cargo.toml.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Writes the page to `dir` and returns where it is.
pub fn write(dir: &Path, theme: Theme, lang: Lang) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join("help.html");
    fs::write(&path, page(theme, lang))?;
    Ok(path)
}

fn page(theme: Theme, lang: Lang) -> String {
    let scheme = match theme {
        Theme::System => "light dark",
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    let mut body = String::new();
    html::push_html(&mut body, Parser::new_ext(lang.pick(ENGLISH, GERMAN), Options::ENABLE_TABLES));
    // Below the title, in both languages.
    let body = body.replacen("</h1>", &format!("</h1>\n<p class=\"version\">Version {VERSION}</p>"), 1);
    let (tag, title) = lang.pick(("en", "Futschi Help"), ("de", "Futschi-Hilfe"));
    format!(
        "<!DOCTYPE html>\n<html lang=\"{tag}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n\
         <style>\n:root {{ color-scheme: {scheme}; }}\n{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::fake::TempDir;

    #[test]
    fn the_manual_becomes_a_page_in_the_chosen_theme() {
        let dir = TempDir::new();
        let page = |theme| fs::read_to_string(write(&dir.join("new"), theme, Lang::En).unwrap()).unwrap();
        let dark = page(Theme::Dark);
        assert!(dark.contains("<h1>Futschi Help</h1>") && dark.contains("<table>"));
        assert!(dark.contains("color-scheme: dark;"));
        assert!(dark.contains(&format!("</h1>\n<p class=\"version\">Version {VERSION}</p>")));
        assert!(page(Theme::System).contains("color-scheme: light dark;"));
    }

    #[test]
    fn both_languages_say_the_same() {
        // The model names in the camera tables, and how the page is divided.
        let models = |text: &str| -> Vec<String> {
            // However the columns are padded.
            let first = |l: &str| l.split('|').nth(1).is_some_and(|c| c.trim() == "X100");
            let rows = text.lines().skip_while(|l| !first(l)).take_while(|l| l.starts_with('|'));
            rows.map(|l| l.split('|').nth(2).unwrap().trim().to_owned()).collect()
        };
        let headings = |text: &str| text.lines().filter(|l| l.starts_with("## ")).count();
        assert_eq!(models(ENGLISH).len(), 10);
        assert_eq!(models(ENGLISH), models(GERMAN));
        assert_eq!(models(ENGLISH), models(include_str!("../README.md")));
        assert_eq!(headings(ENGLISH), headings(GERMAN));
        let german = page(Theme::System, Lang::De);
        assert!(german.contains("<html lang=\"de\">") && german.contains(&format!("Version {VERSION}")));
    }
}
