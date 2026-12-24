//! Kanmli's small settings file (`%LOCALAPPDATA%\Kanmli\settings.toml`).
//!
//! Written only from the tray menu (mouse path); read at activation and picked up by mtime between
//! words. Never written from the keystroke path, never in AppContainer apps or on the secure desktop.

use kanmli_core::{api, Kanmli};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `KANMLI_*` dialect constants of `kanmli-core`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dialect(pub u32);

impl Dialect {
    pub const DARIJA: Dialect = Dialect(0);
    pub const STANDARD: Dialect = Dialect(1);
    pub const AUTOMATIC: Dialect = Dialect(2);
    pub const EGYPTIAN: Dialect = Dialect(3);
    pub const LEVANTINE: Dialect = Dialect(4);
    pub const GULF: Dialect = Dialect(5);
    pub const IRAQI: Dialect = Dialect(6);

    /// Menu order, Darija first (README.md §Dialects).
    pub const MENU: [Dialect; 7] = [
        Self::DARIJA,
        Self::STANDARD,
        Self::EGYPTIAN,
        Self::LEVANTINE,
        Self::GULF,
        Self::IRAQI,
        Self::AUTOMATIC,
    ];

    pub fn from_key(s: &str) -> Option<Self> {
        let d = match s {
            "darija" => Self::DARIJA,
            "standard" => Self::STANDARD,
            "automatic" => Self::AUTOMATIC,
            "egyptian" => Self::EGYPTIAN,
            "levantine" => Self::LEVANTINE,
            "gulf" => Self::GULF,
            "iraqi" => Self::IRAQI,
            _ => return None,
        };
        Some(d)
    }

    pub fn key(self) -> &'static str {
        match self.0 {
            0 => "darija",
            1 => "standard",
            2 => "automatic",
            3 => "egyptian",
            4 => "levantine",
            5 => "gulf",
            6 => "iraqi",
            _ => "darija",
        }
    }

    pub fn name(self) -> &'static str {
        match self.0 {
            0 => "Darija (Moroccan)",
            1 => "Standard Arabic",
            2 => "Automatic",
            3 => "Egyptian",
            4 => "Levantine",
            5 => "Gulf",
            6 => "Iraqi",
            _ => "Darija (Moroccan)",
        }
    }

    /// Footer/badge text of the candidate window (README.md §Dialects).
    pub fn badge(self) -> String {
        let arabic = match self.0 {
            0 => "دارجة",
            1 => "فصحى",
            2 => "تلقائي",
            3 => "مصري",
            4 => "شامي",
            5 => "خليجي",
            6 => "عراقي",
            _ => "دارجة",
        };
        let en = match self.0 {
            0 => "Darija",
            1 => "Standard",
            2 => "Automatic",
            3 => "Egyptian",
            4 => "Levantine",
            5 => "Gulf",
            6 => "Iraqi",
            _ => "Darija",
        };
        format!("{arabic} · {en}")
    }
}

/// Which Latin layout translates the keys while Kanmli is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letters {
    /// Follow the first loaded Latin layout (French if present, else US).
    Follow,
    French,
    Us,
}

impl Letters {
    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "follow" => Some(Self::Follow),
            "french" => Some(Self::French),
            "us" => Some(Self::Us),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::French => "french",
            Self::Us => "us",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub dialect: Dialect,
    pub previous_dialect: Dialect,
    pub letters: Letters,
    /// AZERTY digit-row option (on by default).
    pub digit_row: bool,
    pub learning: bool,
    pub theme: Theme,
    pub tray_icon: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dialect: Dialect::DARIJA,
            previous_dialect: Dialect::STANDARD,
            letters: Letters::Follow,
            digit_row: true,
            learning: true,
            theme: Theme::Light,
            tray_icon: true,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        kanmli_paths::settings_path()
    }

    pub fn load() -> (Self, Option<SystemTime>) {
        let path = Self::path();
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        let mut s = Self::default();
        let Ok(text) = std::fs::read_to_string(&path) else {
            return (s, mtime);
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "dialect" => {
                    if let Some(d) = Dialect::from_key(v) {
                        s.dialect = d;
                    }
                }
                "previous_dialect" => {
                    if let Some(d) = Dialect::from_key(v) {
                        s.previous_dialect = d;
                    }
                }
                "letters" => {
                    if let Some(l) = Letters::from_key(v) {
                        s.letters = l;
                    }
                }
                "digit_row" => s.digit_row = v != "false" && v != "0",
                "learning" => s.learning = v != "false" && v != "0",
                "theme" => {
                    s.theme = if v == "dark" {
                        Theme::Dark
                    } else {
                        Theme::Light
                    }
                }
                "tray_icon" => s.tray_icon = v != "false" && v != "0",
                _ => {}
            }
        }
        if s.previous_dialect == s.dialect {
            s.previous_dialect = if s.dialect == Dialect::DARIJA {
                Dialect::STANDARD
            } else {
                Dialect::DARIJA
            };
        }
        (s, mtime)
    }

    /// Write through a temporary file in the same folder. Never called on the key path.
    pub fn save(&self) -> Option<SystemTime> {
        let path = Self::path();
        std::fs::create_dir_all(path.parent()?).ok()?;
        let text = format!(
            "dialect = {}\nprevious_dialect = {}\nletters = {}\ndigit_row = {}\nlearning = {}\ntheme = {}\ntray_icon = {}\n",
            self.dialect.key(),
            self.previous_dialect.key(),
            self.letters.key(),
            self.digit_row,
            self.learning,
            if self.theme == Theme::Dark { "dark" } else { "light" },
            self.tray_icon,
        );
        let tmp = path.with_extension("toml.kanmli-tmp");
        std::fs::write(&tmp, text).ok()?;
        std::fs::rename(&tmp, &path).ok()?;
        std::fs::metadata(&path).and_then(|m| m.modified()).ok()
    }

    /// Apply the chosen dialect to the engine and remember the previous one for Ctrl+Shift+D.
    pub fn choose_dialect(&mut self, new: Dialect, kn: &mut Kanmli) {
        if new == self.dialect {
            return;
        }
        self.previous_dialect = self.dialect;
        self.dialect = new;
        kn.choose_dialect(new.0);
    }

    /// Ctrl+Shift+D: swap the current and previous dialects.
    pub fn switch_to_previous(&mut self) {
        std::mem::swap(&mut self.dialect, &mut self.previous_dialect);
    }

    pub fn score_line(&self, kn: &Kanmli) -> String {
        let t = kn.score_totals(7);
        if t.committed == 0 {
            return "First choice right: no words yet (last 7 days)".into();
        }
        let pct = (t.kept * 100 + t.committed.max(1) / 2) / t.committed.max(1);
        format!(
            "First choice right: {pct}% of {} words (last 7 days)",
            t.committed
        )
    }

    pub fn base_line(kn: &Kanmli) -> String {
        let b: api::BaseInfo = kn.base_info();
        if !b.is_active() {
            return "Base: none (Kanmli's own suggestions)".into();
        }
        format!("Base: {}, {} entries", b.name, b.entries)
    }
}

/// Detect mtime change (returns fresh settings if changed since `mtime`).
pub fn reload(mtime: Option<SystemTime>) -> (Settings, Option<SystemTime>, bool) {
    let (s, now) = Settings::load();
    let changed = now != mtime;
    (s, now, changed)
}

/// Ensure the settings file path is writable (used only when the menu is shown).
pub fn writable(path: &Path) -> bool {
    !kanmli_paths::is_app_container() && path.parent().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_darija() {
        let (s, _) = Settings::load();
        assert_eq!(s.dialect, Dialect::DARIJA);
        assert_eq!(s.previous_dialect, Dialect::STANDARD);
        assert!(s.digit_row);
        assert!(s.learning);
        assert_eq!(Dialect::MENU.len(), 7);
    }
}
