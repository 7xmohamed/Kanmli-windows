//! Pure Kanmli key routing, ported from `app/Sources/Composer.swift`.
//! No Windows types: `OnTestKeyDown` and `OnKeyDown` call `classify` with identical inputs.

use t3a_engine::normalize::is_token_char;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    NumpadDigit(char),
    Backspace,
    Space,
    Enter,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Delete,
    PageUp,
    PageDown,
    /// A modifier pressed on its own: never eaten, never commits.
    Modifier,
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Ctrl+Alt that produced a character (AltGr): treated as a plain printable key.
    pub altgr: bool,
}

impl Mods {
    pub fn command(&self) -> bool {
        !self.altgr && (self.ctrl || self.alt || self.win)
    }
    /// Exact Ctrl+Shift+D (dialect switch), no Alt or Win.
    pub fn dialect_switch(&self) -> bool {
        !self.altgr && !self.alt && !self.win && self.ctrl && self.shift
    }
    /// Alt+1..9 candidate pick, no Ctrl or Win.
    pub fn pick(&self) -> bool {
        !self.altgr && !self.ctrl && !self.win && self.alt
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMode {
    Off,
    /// Normal text field: transliterate Arabizi, learn from choices.
    Normal,
    /// Password, PIN, number, URL/e-mail scopes: Latin characters only, no learning.
    Latin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeClass {
    Normal,
    Latin,
    NoLearning,
}

/// Win32 `InputScope` numbers (inputscope.h), from the vendored keyboard's TSF safety rules.
pub fn classify_scopes(scopes: &[i32]) -> ScopeClass {
    const LATIN: &[i32] = &[
        31, 63, 64, 65, 66, 28, 29, 39, 32, 33, 34, 35, 20, 21, 22, 23, 24, 25, 26, 27, 36, 37, 38,
    ];
    const IS_PRIVATE: i32 = 61;
    if scopes.iter().any(|s| LATIN.contains(s)) {
        ScopeClass::Latin
    } else if scopes.contains(&IS_PRIVATE) {
        ScopeClass::NoLearning
    } else {
        ScopeClass::Normal
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouterState {
    pub context: ContextMode,
    pub composing: bool,
    pub last_arabic: bool,
    pub reedit_anchor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass,
    /// Push a character into the Kanmli engine.
    AppendChar(char),
    /// Push a numpad digit (always a literal number).
    AppendNumpadDigit(char),
    /// Insert a Latin character directly (password / number fields).
    InsertLatin(char),
    /// Insert a character directly, with Arabic punctuation mapping after an Arabic word.
    InsertPunctuation(char),
    /// Edit the Latin buffer while composing.
    Backspace,
    /// Backspace right after a commit: reopen the word with its candidate list.
    ReEdit,
    /// Move the candidate highlight by `delta` (1 or collapsedCount = 5).
    Move(i32),
    /// Explicit pick of candidate `n` (0-based) via Alt+1…Alt+9.
    Pick(usize),
    CommitSpace,
    CommitNoSpace,
    CommitRawSpace,
    CommitRaw,
    CommitThenPunctuation(char),
    /// Commit the highlighted word, then let the host process the key (shortcuts, arrows).
    CommitAndReinject,
    SwitchDialect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub eat: bool,
    pub action: Action,
}

const fn eat(action: Action) -> Decision {
    Decision { eat: true, action }
}
const PASS: Decision = Decision {
    eat: false,
    action: Action::Pass,
};

/// The collapsed candidate count before ↓ expands the list (README.md §Typing).
pub const COLLAPSED_COUNT: i32 = 5;

pub fn classify(s: &RouterState, key: Key, m: Mods) -> Decision {
    if s.context == ContextMode::Off || key == Key::Modifier {
        return PASS;
    }
    // Ctrl+Shift+D switches between the last two dialects (README.md §Dialects).
    if m.dialect_switch() && matches!(key, Key::Char('d' | 'D')) {
        return eat(Action::SwitchDialect);
    }
    if s.context == ContextMode::Latin {
        return match key {
            Key::Char(c) if !m.command() => eat(Action::InsertLatin(c)),
            Key::NumpadDigit(d) if !m.command() => eat(Action::InsertLatin(d)),
            _ => PASS,
        };
    }
    // Alt+1…Alt+9: pick a candidate while composing.
    if s.composing && m.pick() {
        if let Key::Char(c @ '1'..='9') = key {
            return eat(Action::Pick((c as u8 - b'1') as usize));
        }
    }
    if s.composing {
        return eat(match key {
            _ if m.command() => Action::CommitAndReinject,
            Key::Space if m.shift => Action::CommitRawSpace,
            Key::Space => Action::CommitSpace,
            Key::Enter => Action::CommitNoSpace,
            Key::Escape => Action::CommitRaw,
            Key::Backspace => Action::Backspace,
            Key::Down => Action::Move(1),
            Key::Up => Action::Move(-1),
            Key::Tab if m.shift => Action::Move(-1),
            Key::Tab => Action::Move(1),
            Key::PageDown => Action::Move(COLLAPSED_COUNT),
            Key::PageUp => Action::Move(-COLLAPSED_COUNT),
            Key::Char(c) if is_token_char(c) => Action::AppendChar(c),
            Key::NumpadDigit(d) => Action::AppendNumpadDigit(d),
            Key::Char(c) => Action::CommitThenPunctuation(c),
            Key::Left
            | Key::Right
            | Key::Home
            | Key::End
            | Key::Delete
            | Key::Other
            | Key::Modifier => Action::CommitAndReinject,
        });
    }
    // Idle
    match key {
        Key::Char(c) if !m.command() && is_token_char(c) => eat(Action::AppendChar(c)),
        Key::NumpadDigit(d) if !m.command() => eat(Action::AppendNumpadDigit(d)),
        Key::Char(c) if !m.command() => eat(Action::InsertPunctuation(c)),
        Key::Backspace if s.reedit_anchor && !m.command() => eat(Action::ReEdit),
        _ => PASS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods {
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
        altgr: false,
    };
    const SHIFT: Mods = Mods {
        shift: true,
        ..NONE
    };
    const CTRL: Mods = Mods { ctrl: true, ..NONE };
    const CTRL_SHIFT: Mods = Mods {
        ctrl: true,
        shift: true,
        ..NONE
    };
    const ALT: Mods = Mods { alt: true, ..NONE };

    fn st(composing: bool) -> RouterState {
        RouterState {
            context: ContextMode::Normal,
            composing,
            last_arabic: false,
            reedit_anchor: false,
        }
    }

    #[test]
    fn idle_word_start_and_reedit() {
        let s = st(false);
        assert_eq!(
            classify(&s, Key::Char('w'), NONE),
            eat(Action::AppendChar('w'))
        );
        assert_eq!(
            classify(&s, Key::Char('3'), NONE),
            eat(Action::AppendChar('3'))
        );
        assert_eq!(
            classify(&s, Key::NumpadDigit('3'), NONE),
            eat(Action::AppendNumpadDigit('3'))
        );
        assert_eq!(classify(&s, Key::Space, NONE), PASS);
        assert_eq!(classify(&s, Key::Char('c'), CTRL), PASS);
        let anchor = RouterState {
            reedit_anchor: true,
            ..s
        };
        assert_eq!(classify(&anchor, Key::Backspace, NONE), eat(Action::ReEdit));
    }

    #[test]
    fn composing_keys_follow_composer() {
        let s = st(true);
        assert_eq!(classify(&s, Key::Space, NONE), eat(Action::CommitSpace));
        assert_eq!(classify(&s, Key::Space, SHIFT), eat(Action::CommitRawSpace));
        assert_eq!(classify(&s, Key::Enter, NONE), eat(Action::CommitNoSpace));
        assert_eq!(classify(&s, Key::Escape, NONE), eat(Action::CommitRaw));
        assert_eq!(classify(&s, Key::Down, NONE), eat(Action::Move(1)));
        assert_eq!(classify(&s, Key::Up, NONE), eat(Action::Move(-1)));
        assert_eq!(classify(&s, Key::Tab, NONE), eat(Action::Move(1)));
        assert_eq!(classify(&s, Key::Tab, SHIFT), eat(Action::Move(-1)));
        assert_eq!(classify(&s, Key::PageDown, NONE), eat(Action::Move(5)));
        assert_eq!(
            classify(&s, Key::Char('a'), NONE),
            eat(Action::AppendChar('a'))
        );
        assert_eq!(
            classify(&s, Key::Char('?'), NONE),
            eat(Action::CommitThenPunctuation('?'))
        );
        assert_eq!(classify(&s, Key::Char('3'), ALT), eat(Action::Pick(2)));
        assert_eq!(
            classify(&s, Key::Char('s'), CTRL),
            eat(Action::CommitAndReinject)
        );
        assert_eq!(classify(&s, Key::Modifier, SHIFT), PASS);
    }

    #[test]
    fn dialect_switch_and_latin_scope() {
        let s = st(false);
        assert_eq!(
            classify(&s, Key::Char('D'), CTRL_SHIFT),
            eat(Action::SwitchDialect)
        );
        let latin = RouterState {
            context: ContextMode::Latin,
            ..s
        };
        assert_eq!(
            classify(&latin, Key::Char('a'), NONE),
            eat(Action::InsertLatin('a'))
        );
        assert_eq!(classify(&latin, Key::Space, NONE), PASS);
        let off = RouterState {
            context: ContextMode::Off,
            ..s
        };
        assert_eq!(classify(&off, Key::Char('a'), NONE), PASS);
    }

    #[test]
    fn input_scopes_gate_transliteration_and_learning() {
        assert_eq!(classify_scopes(&[]), ScopeClass::Normal);
        assert_eq!(classify_scopes(&[0]), ScopeClass::Normal);
        assert_eq!(classify_scopes(&[31]), ScopeClass::Latin);
        assert_eq!(classify_scopes(&[64]), ScopeClass::Latin);
        assert_eq!(classify_scopes(&[29]), ScopeClass::Latin);
        assert_eq!(classify_scopes(&[1]), ScopeClass::Normal); // URL: Arabizi allowed
        assert_eq!(classify_scopes(&[61]), ScopeClass::NoLearning);
        assert_eq!(classify_scopes(&[61, 31]), ScopeClass::Latin);
    }
}
