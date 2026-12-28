//! The manual: `help.md` is built in and shown as a web page.

use std::path::{Path, PathBuf};
use std::{fs, io};

use pulldown_cmark::{Options, Parser, html};

use crate::settings::Theme;

const MANUAL: &str = include_str!("../help.md");
const STYLE: &str = include_str!("help.css");

/// Writes the page to `dir` and returns where it is.
pub fn write(dir: &Path, theme: Theme) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join("help.html");
    fs::write(&path, page(theme))?;
    Ok(path)
}

fn page(theme: Theme) -> String {
    let scheme = match theme {
        Theme::System => "light dark",
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    let mut body = String::new();
    html::push_html(&mut body, Parser::new_ext(MANUAL, Options::ENABLE_TABLES));
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>Futschi Help</title>\n\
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
        let page = |theme| fs::read_to_string(write(&dir.join("new"), theme).unwrap()).unwrap();
        let dark = page(Theme::Dark);
        assert!(dark.contains("<h1>Futschi Help</h1>") && dark.contains("<table>"));
        assert!(dark.contains("color-scheme: dark;"));
        assert!(page(Theme::System).contains("color-scheme: light dark;"));
    }
}
