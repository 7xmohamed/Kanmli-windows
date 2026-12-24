//! Integration test of the first milestone (Darija typing with candidates) over the real model.
//! Skipped with a message when the downloaded model is not present.

#![cfg(windows)]

use kanmli_core::{Kanmli, KANMLI_DARIJA, KANMLI_PICK, KANMLI_SPACE};
use kanmli_tip::keyrouter::{classify, Action, ContextMode, Key, Mods, RouterState};
use kanmli_tip::settings::{Dialect, Settings};
use std::ffi::CString;
use std::path::PathBuf;

fn model() -> Option<PathBuf> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/type3arabi.dat");
    p.exists().then_some(p)
}

fn open() -> Option<Box<Kanmli>> {
    let p = model()?;
    let m = CString::new(p.to_string_lossy().as_bytes()).ok()?;
    // SAFETY: NUL-terminated UTF-8 path, NULL user dir (no persistent learning in tests).
    let ptr = unsafe { kanmli_core::kanmli_open(m.as_ptr(), std::ptr::null()) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: live pointer from kanmli_open, owned by this Box.
    Some(unsafe { Box::from_raw(ptr) })
}

const NONE: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
    win: false,
    altgr: false,
};

fn route(composing: bool, key: Key, mods: Mods) -> Action {
    let st = RouterState {
        context: ContextMode::Normal,
        composing,
        last_arabic: false,
        reedit_anchor: false,
    };
    classify(&st, key, mods).action
}

#[test]
fn darija_is_the_default_dialect() {
    assert_eq!(Settings::default().dialect, Dialect::DARIJA);
    assert_eq!(Dialect::DARIJA.0, KANMLI_DARIJA);
}

#[test]
fn darija_typing_with_candidates_in_notepad_model() {
    let Some(mut kn) = open() else {
        eprintln!("skipped: target/type3arabi.dat not found");
        return;
    };
    let mut out = Vec::new();
    for word in "wach 3ndek lwa9t daba".split(' ') {
        for ch in word.chars() {
            let action = route(!kn.list().is_empty(), Key::Char(ch), NONE);
            assert_eq!(action, Action::AppendChar(ch));
            let list = kn.push_char(ch);
            assert!(!list.is_empty());
            assert_eq!(
                list.raw,
                word.chars().take_while(|&c| c != ' ').collect::<String>()
            );
            assert_eq!(list.dialect, "MAG");
            assert_eq!(list.items.last().unwrap().kind, "RawLatin");
        }
        let action = route(true, Key::Space, NONE);
        assert_eq!(action, Action::CommitSpace);
        let r = kn.commit_at(0, KANMLI_SPACE);
        assert!(r.space);
        out.push(r.t);
    }
    assert_eq!(out.join(" "), "واش عندك الوقت دابا");

    // Explicit pick of the second candidate: full learning weight, no space needed on Enter.
    for ch in "salam".chars() {
        kn.push_char(ch);
    }
    assert!(kn.list().choice_count() >= 1);
    let pick = route(true, Key::Char('2'), Mods { alt: true, ..NONE });
    assert_eq!(pick, Action::Pick(1));
    let r = kn.commit_at(1, KANMLI_PICK);
    assert!(!r.latin.is_empty());
}

#[test]
fn dialect_switch_chord() {
    let st = RouterState {
        context: ContextMode::Normal,
        composing: false,
        last_arabic: false,
        reedit_anchor: false,
    };
    assert_eq!(
        classify(
            &st,
            Key::Char('d'),
            Mods {
                ctrl: true,
                shift: true,
                ..NONE
            }
        )
        .action,
        Action::SwitchDialect
    );
}
