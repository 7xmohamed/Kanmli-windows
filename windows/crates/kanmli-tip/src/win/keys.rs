//! Keystroke translation from Windows virtual keys and scan codes into Kanmli's `Key` and `Mods`.
//!
//! Kanmli translates the physical key itself, like `app/Sources/KeyLayout.swift`: French AZERTY and
//! US QWERTY have built-in scan-code tables, so both work regardless of which Latin layout Windows
//! currently has loaded. `Letters::Follow` uses the user's first loaded Latin HKL via `ToUnicodeEx`
//! (flag 0x4 = no kernel dead-key state mutation), falling back to the US table.
//! `LoadKeyboardLayout` is never called.

use crate::keyrouter::{Key, Mods};
use crate::settings::Letters;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayoutList, GetKeyboardState, MapVirtualKeyExW, ToUnicodeEx, HKL,
    MAPVK_VSC_TO_VK_EX, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_HOME, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LWIN, VK_MENU, VK_NEXT, VK_NUMPAD0, VK_NUMPAD9,
    VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RWIN, VK_SHIFT, VK_SPACE, VK_TAB,
    VK_UP,
};

const LANG_ARABIC: u16 = 0x01;
const LANG_HEBREW: u16 = 0x0D;
const LANG_URDU: u16 = 0x20;
const LANG_FARSI: u16 = 0x29;
const LANG_FRENCH: u16 = 0x0C;

fn down(vk: u16) -> bool {
    // SAFETY: GetKeyState has no preconditions.
    (unsafe { GetKeyState(vk as i32) } as u16 & 0x8000) != 0
}

pub fn read_mods() -> Mods {
    let shift = down(VK_SHIFT.0);
    let ctrl = down(VK_CONTROL.0);
    let alt = down(VK_MENU.0);
    let win = down(VK_LWIN.0) || down(VK_RWIN.0);
    let altgr = down(VK_RMENU.0) && ctrl;
    Mods {
        shift,
        ctrl: ctrl && !altgr,
        alt: alt && !altgr,
        win,
        altgr,
    }
}

/// US QWERTY by scan code: (scan, normal, shifted).
const US_FALLBACK: [(u8, char, char); 47] = [
    (0x02, '1', '!'),
    (0x03, '2', '@'),
    (0x04, '3', '#'),
    (0x05, '4', '$'),
    (0x06, '5', '%'),
    (0x07, '6', '^'),
    (0x08, '7', '&'),
    (0x09, '8', '*'),
    (0x0A, '9', '('),
    (0x0B, '0', ')'),
    (0x0C, '-', '_'),
    (0x0D, '=', '+'),
    (0x10, 'q', 'Q'),
    (0x11, 'w', 'W'),
    (0x12, 'e', 'E'),
    (0x13, 'r', 'R'),
    (0x14, 't', 'T'),
    (0x15, 'y', 'Y'),
    (0x16, 'u', 'U'),
    (0x17, 'i', 'I'),
    (0x18, 'o', 'O'),
    (0x19, 'p', 'P'),
    (0x1A, '[', '{'),
    (0x1B, ']', '}'),
    (0x1E, 'a', 'A'),
    (0x1F, 's', 'S'),
    (0x20, 'd', 'D'),
    (0x21, 'f', 'F'),
    (0x22, 'g', 'G'),
    (0x23, 'h', 'H'),
    (0x24, 'j', 'J'),
    (0x25, 'k', 'K'),
    (0x26, 'l', 'L'),
    (0x27, ';', ':'),
    (0x28, '\'', '"'),
    (0x29, '`', '~'),
    (0x2B, '\\', '|'),
    (0x2C, 'z', 'Z'),
    (0x2D, 'x', 'X'),
    (0x2E, 'c', 'C'),
    (0x2F, 'v', 'V'),
    (0x30, 'b', 'B'),
    (0x31, 'n', 'N'),
    (0x32, 'm', 'M'),
    (0x33, ',', '<'),
    (0x34, '.', '>'),
    (0x35, '/', '?'),
];

/// French AZERTY (PC) by scan code: (scan, normal, shifted). Dead keys `^` and `¨` are returned
/// as themselves; they are not part of Arabizi and are simply passed through.
const FR_AZERTY: [(u8, char, char); 47] = [
    (0x02, '&', '1'),
    (0x03, 'é', '2'),
    (0x04, '"', '3'),
    (0x05, '\'', '4'),
    (0x06, '(', '5'),
    (0x07, '-', '6'),
    (0x08, 'è', '7'),
    (0x09, '_', '8'),
    (0x0A, 'ç', '9'),
    (0x0B, 'à', '0'),
    (0x0C, ')', '°'),
    (0x0D, '=', '+'),
    (0x10, 'a', 'A'),
    (0x11, 'z', 'Z'),
    (0x12, 'e', 'E'),
    (0x13, 'r', 'R'),
    (0x14, 't', 'T'),
    (0x15, 'y', 'Y'),
    (0x16, 'u', 'U'),
    (0x17, 'i', 'I'),
    (0x18, 'o', 'O'),
    (0x19, 'p', 'P'),
    (0x1A, '^', '¨'),
    (0x1B, '$', '£'),
    (0x1E, 'q', 'Q'),
    (0x1F, 's', 'S'),
    (0x20, 'd', 'D'),
    (0x21, 'f', 'F'),
    (0x22, 'g', 'G'),
    (0x23, 'h', 'H'),
    (0x24, 'j', 'J'),
    (0x25, 'k', 'K'),
    (0x26, 'l', 'L'),
    (0x27, 'm', 'M'),
    (0x28, 'ù', '%'),
    (0x29, '*', 'µ'),
    (0x2B, '<', '>'),
    (0x2C, 'w', 'W'),
    (0x2D, 'x', 'X'),
    (0x2E, 'c', 'C'),
    (0x2F, 'v', 'V'),
    (0x30, 'b', 'B'),
    (0x31, 'n', 'N'),
    (0x32, ',', '?'),
    (0x33, ';', '.'),
    (0x34, ':', '/'),
    (0x35, '!', '§'),
];

fn table_char(table: &[(u8, char, char)], scan: u32, shift: bool, caps: bool) -> Option<char> {
    let (_, normal, shifted) = table.iter().find(|e| e.0 as u32 == scan)?;
    let upper = if normal.is_ascii_alphabetic() {
        shift ^ caps
    } else {
        shift
    };
    Some(if upper { *shifted } else { *normal })
}

fn us_fallback(scan: u32, shift: bool, caps: bool) -> Option<char> {
    table_char(&US_FALLBACK, scan, shift, caps)
}

fn fr_fallback(scan: u32, shift: bool, caps: bool) -> Option<char> {
    table_char(&FR_AZERTY, scan, shift, caps)
}

/// True for the French (France) AZERTY layout: its keyboard layout id (the HKL's high word) is
/// 0x040C. The layout's *language* must not decide this: French is also used with QWERTY layouts
/// (Canadian French) and QWERTZ (Switzerland), which keep their own keys.
fn is_french_azerty(klid_word: u16) -> bool {
    (klid_word & 0x3FF) == LANG_FRENCH
}

/// First loaded Latin HKL, and whether it is the French (France) AZERTY layout. `None` ⇒ built-in
/// table.
fn latin_layout() -> Option<(HKL, bool)> {
    let mut list = [HKL::default(); 32];
    // SAFETY: the slice is a valid writable buffer.
    let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) } as usize;
    list[..n.min(list.len())]
        .iter()
        .copied()
        .find(|hkl| {
            let primary = (hkl.0 as usize as u16) & 0x3FF;
            !matches!(primary, LANG_ARABIC | LANG_HEBREW | LANG_URDU | LANG_FARSI)
        })
        .map(|hkl| {
            let klid = (hkl.0 as usize >> 16) as u16;
            (hkl, is_french_azerty(klid))
        })
}

/// The Latin layout `Follow` currently picks, for the menu ("French (AZERTY)", "US (QWERTY)",
/// "your Windows layout").
pub fn follow_hint() -> String {
    match latin_layout() {
        Some((_, true)) => "French (AZERTY)".into(),
        Some((hkl, false)) => {
            let klid = ((hkl.0 as usize >> 16) as u16) & 0x3FF;
            if klid == 0x09 {
                "US (QWERTY)".into()
            } else {
                "your Windows layout".into()
            }
        }
        None => "US (QWERTY)".into(),
    }
}

/// True when the AZERTY digit-row option should apply (French letters explicitly, or Follow and
/// the first loaded Latin layout is French).
fn effective_french(letters: Letters) -> bool {
    match letters {
        Letters::French => true,
        Letters::Us => false,
        Letters::Follow => latin_layout().is_some_and(|(_, fr)| fr),
    }
}

fn hkl_char(scan: u32, shift: bool, caps: bool, mods: Mods, hkl: HKL) -> Option<char> {
    // SAFETY: plain Win32 queries with valid buffers; flag 0x4 = do not change kernel keyboard
    // state (dead keys), so the host's own translation is unaffected.
    unsafe {
        let vk = MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, Some(hkl));
        if vk == 0 {
            return None;
        }
        let mut state = [0u8; 256];
        let _ = GetKeyboardState(&mut state);
        if !mods.altgr {
            for k in [
                VK_CONTROL,
                VK_LCONTROL,
                VK_RCONTROL,
                VK_MENU,
                VK_LMENU,
                VK_RMENU,
            ] {
                state[k.0 as usize] = 0;
            }
        }
        state[VK_SHIFT.0 as usize] = if shift { 0x80 } else { 0 };
        state[VK_CAPITAL.0 as usize] = if caps { 0x01 } else { 0 };
        let mut buf = [0u16; 4];
        let n = ToUnicodeEx(vk, scan, &state, &mut buf, 0x4, Some(hkl));
        if n == 1 {
            char::from_u32(buf[0] as u32).filter(|c| !c.is_control())
        } else {
            None
        }
    }
}

fn latin_char(scan: u32, extended: bool, mods: Mods, letters: Letters) -> Option<(char, bool)> {
    if extended {
        return None;
    }
    let caps = (unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1) != 0;
    let fr = effective_french(letters);
    match letters {
        Letters::French => fr_fallback(scan, mods.shift, caps).map(|c| (c, true)),
        Letters::Us => us_fallback(scan, mods.shift, caps).map(|c| (c, false)),
        Letters::Follow => match latin_layout() {
            Some((hkl, is_fr)) => hkl_char(scan, mods.shift, caps, mods, hkl).map(|c| (c, is_fr)),
            None => us_fallback(scan, mods.shift, caps).map(|c| (c, false)),
        },
    }
    .or_else(|| {
        if fr {
            fr_fallback(scan, mods.shift, caps).map(|c| (c, true))
        } else {
            us_fallback(scan, mods.shift, caps).map(|c| (c, false))
        }
    })
}

/// Kanmli's AZERTY digit-row rule (`app/Sources/Composer.swift` §digitRow):
/// - without Shift, keys of 2 3 5 6 7 8 9 give the digits (at word start and inside a word);
/// - with Shift they give the layout's unshifted character (é " ( - è _ ç);
/// - 1 and 0 keep their characters (& à) except inside a number;
/// - 4 stays the apostrophe (`3'`, `7'`) except inside a number of 2+ digits or after a digit
///   other than 3 and 7.
fn azerty_digit_row(scan: u32, mods: Mods, raw: &str) -> Option<char> {
    let digit = match scan {
        0x02 => '1',
        0x03 => '2',
        0x04 => '3',
        0x05 => '4',
        0x06 => '5',
        0x07 => '6',
        0x08 => '7',
        0x09 => '8',
        0x0A => '9',
        0x0B => '0',
        _ => return None,
    };
    let in_number = !raw.is_empty() && raw.chars().all(|c| c.is_ascii() && c.is_ascii_digit());
    if mods.shift {
        return match digit {
            '2'..='3' | '5'..='9' => fr_fallback(scan, false, false),
            _ => None,
        };
    }
    match digit {
        '1' | '0' => in_number.then_some(digit),
        '4' => (in_number
            && (raw.chars().count() >= 2 || !"37".contains(raw.chars().last().unwrap())))
        .then_some('4'),
        _ => Some(digit),
    }
}

pub fn translate_key(
    wparam: WPARAM,
    lparam: LPARAM,
    letters: Letters,
    digit_row_auto: bool,
    raw: &str,
) -> (Key, Mods) {
    let mods = read_mods();
    let vk = wparam.0 as u16;
    let scan = ((lparam.0 >> 16) & 0xFF) as u32;
    let extended = ((lparam.0 >> 24) & 1) != 0;

    // Alt+<physical digit row> selects candidate 1..9 on both AZERTY and QWERTY, regardless of
    // the digit-row option.
    if mods.pick() && !extended && (0x02..=0x0A).contains(&scan) {
        return (Key::Char((b'1' + (scan - 0x02) as u8) as char), mods);
    }

    let key = match vk {
        0x10 | 0x11 | 0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xA5 => Key::Modifier,
        v if v == VK_SPACE.0 => Key::Space,
        v if v == VK_RETURN.0 => Key::Enter,
        v if v == VK_ESCAPE.0 => Key::Escape,
        v if v == VK_BACK.0 => Key::Backspace,
        v if v == VK_TAB.0 => Key::Tab,
        v if v == VK_UP.0 => Key::Up,
        v if v == VK_DOWN.0 => Key::Down,
        v if v == VK_LEFT.0 => Key::Left,
        v if v == VK_RIGHT.0 => Key::Right,
        v if v == VK_PRIOR.0 => Key::PageUp,
        v if v == VK_NEXT.0 => Key::PageDown,
        v if v == VK_HOME.0 => Key::Home,
        v if v == VK_END.0 => Key::End,
        v if v == VK_DELETE.0 => Key::Delete,
        v if (VK_NUMPAD0.0..=VK_NUMPAD9.0).contains(&v) => {
            Key::NumpadDigit((b'0' + (v - VK_NUMPAD0.0) as u8) as char)
        }
        _ => match latin_char(scan, extended, mods, letters) {
            Some((c, is_french)) => {
                let c = if digit_row_auto && is_french && !mods.alt && !mods.win {
                    azerty_digit_row(scan, mods, raw).unwrap_or(c)
                } else {
                    c
                };
                Key::Char(c)
            }
            None => Key::Other,
        },
    };
    (key, mods)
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

    #[test]
    fn built_in_layouts() {
        assert_eq!(us_fallback(0x10, false, false), Some('q'));
        assert_eq!(us_fallback(0x10, true, false), Some('Q'));
        assert_eq!(us_fallback(0x04, false, true), Some('3'));
        assert_eq!(fr_fallback(0x10, false, false), Some('a'));
        assert_eq!(fr_fallback(0x11, false, false), Some('z'));
        assert_eq!(fr_fallback(0x1E, false, false), Some('q'));
        assert_eq!(fr_fallback(0x03, false, false), Some('é'));
        assert_eq!(fr_fallback(0x03, true, false), Some('2'));
        assert_eq!(fr_fallback(0x05, false, false), Some('\''));
    }

    #[test]
    fn french_azerty_is_decided_by_layout_not_language() {
        assert!(is_french_azerty(0x040C)); // French (France) AZERTY
        assert!(!is_french_azerty(0x0409)); // US QWERTY
        assert!(!is_french_azerty(0x1009)); // QWERTY under a French-speaking language (e.g. Canada)
        assert!(!is_french_azerty(0x0807)); // Swiss German QWERTZ
    }

    #[test]
    fn azerty_digit_row_behavior() {
        // Without Shift: 2 3 5 6 7 8 9
        assert_eq!(azerty_digit_row(0x03, NONE, ""), Some('2'));
        assert_eq!(azerty_digit_row(0x04, NONE, ""), Some('3'));
        assert_eq!(azerty_digit_row(0x0A, NONE, ""), Some('9'));
        // With Shift: unshifted French characters
        assert_eq!(azerty_digit_row(0x03, SHIFT, ""), Some('é'));
        assert_eq!(azerty_digit_row(0x09, SHIFT, ""), Some('_'));
        // Apostrophe key stays apostrophe for 3' and 7', becomes 4 inside numbers
        assert_eq!(azerty_digit_row(0x05, NONE, "3"), None);
        assert_eq!(azerty_digit_row(0x05, NONE, "202"), Some('4'));
        assert_eq!(azerty_digit_row(0x05, NONE, "9"), Some('4'));
        // 1 and 0 only inside a number
        assert_eq!(azerty_digit_row(0x02, NONE, ""), None);
        assert_eq!(azerty_digit_row(0x02, NONE, "20"), Some('1'));
    }
}
