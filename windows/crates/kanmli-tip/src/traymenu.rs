//! Kanmli's small input-indicator (tray) menu: dialects, letters layout, AZERTY digit row,
//! learning, forget, about. No Tauri Settings app.

use crate::settings::{Dialect, Letters, Settings, Theme};

pub const CMD_DIALECT: u32 = 10; // + index in Dialect::MENU
pub const CMD_LETTERS_FOLLOW: u32 = 20;
pub const CMD_LETTERS_FRENCH: u32 = 21;
pub const CMD_LETTERS_US: u32 = 22;
pub const CMD_DIGIT_ROW: u32 = 23;
pub const CMD_LEARNING: u32 = 24;
pub const CMD_THEME: u32 = 25;
pub const CMD_FORGET: u32 = 26;
pub const CMD_ABOUT: u32 = 27;
pub const CMD_WINDOWS_LATIN: u32 = 28;
pub const CMD_HIDE_ICON: u32 = 29;
pub const CMD_RECENT: u32 = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Entry {
        id: u32,
        text: String,
        checked: bool,
        radio: bool,
        enabled: bool,
    },
    Separator,
    Submenu {
        text: String,
        items: Vec<Item>,
        enabled: bool,
    },
}

fn entry(id: u32, text: impl Into<String>, checked: bool, radio: bool, enabled: bool) -> Item {
    Item::Entry {
        id,
        text: text.into(),
        checked,
        radio,
        enabled,
    }
}

pub fn build(s: &Settings, score_line: &str, base_line: &str, can_write: bool) -> Vec<Item> {
    let w = can_write;
    let mut m = vec![
        entry(
            CMD_WINDOWS_LATIN,
            "Latin keyboard (Windows)",
            false,
            false,
            true,
        ),
        Item::Separator,
        Item::Submenu {
            text: "Dialect".into(),
            enabled: w,
            items: Dialect::MENU
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let shortcut = if *d == s.previous_dialect {
                        "\tCtrl+Shift+D"
                    } else {
                        ""
                    };
                    entry(
                        CMD_DIALECT + i as u32,
                        format!(
                            "{} — {}{}",
                            d.name(),
                            d.badge().split(' ').next().unwrap_or(""),
                            shortcut
                        ),
                        *d == s.dialect,
                        true,
                        w,
                    )
                })
                .collect(),
        },
        Item::Submenu {
            text: "Letters".into(),
            enabled: w,
            items: vec![
                entry(
                    CMD_LETTERS_FRENCH,
                    "French (AZERTY)",
                    s.letters == Letters::French,
                    true,
                    w,
                ),
                entry(
                    CMD_LETTERS_US,
                    "US (QWERTY)",
                    s.letters == Letters::Us,
                    true,
                    w,
                ),
                entry(
                    CMD_LETTERS_FOLLOW,
                    "Follow my last Latin keyboard",
                    s.letters == Letters::Follow,
                    true,
                    w,
                ),
            ],
        },
        entry(
            CMD_DIGIT_ROW,
            "Digit row gives 2 3 5 6 7 8 9 without Shift",
            s.digit_row,
            false,
            w,
        ),
        entry(CMD_LEARNING, "Learn from my choices", s.learning, false, w),
        Item::Separator,
        entry(CMD_RECENT, "Recently learned…", false, false, w),
        entry(CMD_FORGET, "Forget everything I learned…", false, false, w),
        entry(
            CMD_THEME,
            "Dark candidate window",
            s.theme == Theme::Dark,
            false,
            w,
        ),
        Item::Separator,
        entry(CMD_ABOUT, "About Kanmli", false, false, true),
        entry(CMD_HIDE_ICON, "Hide this icon", false, false, w),
    ];
    // Two informational lines in the same menu language (never mixed).
    m.insert(
        8,
        Item::Entry {
            id: u32::MAX,
            text: score_line.to_string(),
            checked: false,
            radio: false,
            enabled: false,
        },
    );
    m.insert(
        9,
        Item::Entry {
            id: u32::MAX,
            text: base_line.to_string(),
            checked: false,
            radio: false,
            enabled: false,
        },
    );
    m
}

/// What a command asks the text service to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    /// Settings changed: save them and apply to the engine.
    Settings,
    Forget,
    About,
    Recent,
    WindowsLatin,
}

pub fn apply(cmd: u32, s: &mut Settings) -> Effect {
    if (CMD_DIALECT..CMD_DIALECT + Dialect::MENU.len() as u32).contains(&cmd) {
        let Some(d) = Dialect::MENU.get((cmd - CMD_DIALECT) as usize).copied() else {
            return Effect::None;
        };
        return if s.dialect == d {
            Effect::None
        } else {
            s.previous_dialect = s.dialect;
            s.dialect = d;
            Effect::Settings
        };
    }
    match cmd {
        CMD_LETTERS_FRENCH => {
            s.letters = Letters::French;
            Effect::Settings
        }
        CMD_LETTERS_US => {
            s.letters = Letters::Us;
            Effect::Settings
        }
        CMD_LETTERS_FOLLOW => {
            s.letters = Letters::Follow;
            Effect::Settings
        }
        CMD_DIGIT_ROW => {
            s.digit_row = !s.digit_row;
            Effect::Settings
        }
        CMD_LEARNING => {
            s.learning = !s.learning;
            Effect::Settings
        }
        CMD_THEME => {
            s.theme = if s.theme == Theme::Dark {
                Theme::Light
            } else {
                Theme::Dark
            };
            Effect::Settings
        }
        CMD_HIDE_ICON => {
            s.tray_icon = false;
            Effect::Settings
        }
        CMD_FORGET => Effect::Forget,
        CMD_ABOUT => Effect::About,
        CMD_RECENT => Effect::Recent,
        CMD_WINDOWS_LATIN => Effect::WindowsLatin,
        _ => Effect::None,
    }
}

/// The Latin keyboard to hand over to from the session's loaded HKLs: English first, else any
/// non-Arabic layout. Windows' hidden US layout under Arabic (0x04090401) is Arabic by language.
pub fn latin_layout(loaded: &[usize]) -> Option<usize> {
    const ARABIC: usize = 0x01;
    const ENGLISH: usize = 0x09;
    let latin = || loaded.iter().copied().filter(|h| h & 0x3FF != ARABIC);
    latin()
        .find(|h| h & 0x3FF == ENGLISH)
        .or_else(|| latin().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_darija_default_and_all_dialects() {
        let s = Settings::default();
        assert_eq!(s.dialect, Dialect::DARIJA);
        let items = build(&s, "First choice right: no words yet", "Base: none", true);
        assert!(items
            .iter()
            .any(|i| matches!(i, Item::Submenu { text, .. } if text == "Dialect")));
        assert!(items
            .iter()
            .any(|i| matches!(i, Item::Entry { text, .. } if text.contains("Digit row"))));
    }

    #[test]
    fn commands_toggle() {
        let mut s = Settings::default();
        assert_eq!(apply(CMD_DIGIT_ROW, &mut s), Effect::Settings);
        assert!(!s.digit_row);
        assert_eq!(apply(CMD_LEARNING, &mut s), Effect::Settings);
        assert!(!s.learning);
        assert_eq!(apply(CMD_DIALECT + 2, &mut s), Effect::Settings); // Egyptian
        assert_eq!(s.dialect, Dialect::EGYPTIAN);
        assert_eq!(s.previous_dialect, Dialect::DARIJA);
    }
}
