//! The world choice, saved on this PC: the selected world, favorites and recent worlds.
//!
//! One small text file in `%LOCALAPPDATA%\Everfall\launcher-prototype.txt`, one `key=value`
//! per line. Nothing else is written, and nothing is sent anywhere. Unknown world ids are
//! dropped on load, so a renamed sample world cannot select nothing.

use std::path::PathBuf;
use std::{fs, io};

use crate::data;
use crate::state::State;

#[derive(Debug, Clone)]
pub(crate) struct Prefs {
    path: PathBuf,
}

impl Prefs {
    /// The preference file for this Windows user, or `None` when there is no local app data.
    pub(crate) fn locate() -> Option<Prefs> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(Prefs::at(
            PathBuf::from(base)
                .join("Everfall")
                .join("launcher-prototype.txt"),
        ))
    }

    pub(crate) fn at(path: PathBuf) -> Prefs {
        Prefs { path }
    }

    /// Applies what the file holds; a missing or unreadable file keeps the defaults.
    pub(crate) fn apply(&self, s: &mut State) {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return;
        };
        parse(&text, s);
    }

    pub(crate) fn save(&self, s: &State) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&self.path, render(s))
    }
}

fn ids(list: &str) -> Vec<&'static str> {
    list.split(',')
        .filter_map(|id| data::server(id.trim()).map(|server| server.id))
        .collect()
}

fn parse(text: &str, s: &mut State) {
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "world" => {
                if let Some(server) = data::server(value.trim()) {
                    s.server = server.id;
                }
            }
            "favorites" => s.favorites = ids(value),
            "recent" => s.recent = ids(value),
            _ => {}
        }
    }
}

fn render(s: &State) -> String {
    format!(
        "world={}\nfavorites={}\nrecent={}\n",
        s.server,
        s.favorites.join(","),
        s.recent.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_survives_a_restart() {
        let path = std::env::temp_dir()
            .join(format!("everfall-launcher-test-{}", std::process::id()))
            .join("prefs.txt");
        let prefs = Prefs::at(path.clone());
        let mut first = State {
            prefs: Some(prefs.clone()),
            ..State::default()
        };
        first.select_server("tidecaller");
        first.toggle_favorite("saltmarrow");
        first.toggle_favorite("greywater");

        let mut second = State::default();
        prefs.apply(&mut second);
        assert_eq!(second.server, "tidecaller");
        assert_eq!(second.favorites, ["ashfall", "greywater"]);
        assert_eq!(second.recent[0], "tidecaller");
        if let Some(dir) = path.parent() {
            fs::remove_dir_all(dir).expect("the test cleans up its own folder");
        }
    }

    #[test]
    fn unknown_worlds_are_dropped() {
        let mut s = State::default();
        parse("world=atlantis\nfavorites=atlantis, greywater\n", &mut s);
        assert_eq!(s.server, "ashfall");
        assert_eq!(s.favorites, ["greywater"]);
    }
}
