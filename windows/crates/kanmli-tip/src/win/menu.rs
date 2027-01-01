//! Kanmli's small menu, shown from the candidate window's settings tab.
//!
//! The taskbar shows only the Windows language indicator for Kanmli (the profile's branding icon,
//! registered with `RegisterProfile`). There is no second taskbar icon: Windows' input indicator
//! shows the branding icon *and* a mode icon when a TIP adds a `GUID_LBI_INPUTMODE` language-bar
//! item, which made Kanmli appear twice next to the Wi-Fi icon. The settings menu therefore lives in
//! the candidate popup instead (the gear tab in its header).

use crate::traymenu::Item;
use crate::win::dll;
use crate::win::guard::guard;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow,
    GetCursorPos, GetMenuItemCount, GetMenuItemInfoW, SetMenuItemInfoW, TrackPopupMenuEx, HMENU,
    MENUITEMINFOW, MFT_RIGHTJUSTIFY, MFT_RIGHTORDER, MF_BYCOMMAND, MF_CHECKED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MIIM_FTYPE, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TPM_TOPALIGN, TPM_VERTICAL, WINDOW_EX_STYLE, WS_POPUP,
};

/// Windows' display language is Arabic: lay the menu out right to left (one language at a time).
pub fn arabic_ui() -> bool {
    // SAFETY: no preconditions.
    (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 0x01
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Show `items` as a popup menu at the cursor. Returns the chosen command id, or `None` when the
/// menu is dismissed. Runs on the mouse path (never the keystroke path).
pub fn show_menu(items: &[Item], rtl: bool) -> Option<u32> {
    guard(None, || {
        // SAFETY: menus (and maybe a temporary window) created and destroyed on this thread;
        // NUL-terminated strings live across each call.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return None;
            };
            fill(menu, items, rtl);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let mut temp: Option<HWND> = None;
            let mut owner = GetFocus();
            if owner.is_invalid() {
                if let Ok(h) = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    PCWSTR::null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(dll::module_handle()),
                    None,
                ) {
                    owner = h;
                    temp = Some(h);
                }
            }
            let mut chosen = None;
            if !owner.is_invalid() {
                let flags = TPM_LEFTALIGN
                    | TPM_TOPALIGN
                    | TPM_VERTICAL
                    | TPM_NONOTIFY
                    | TPM_RETURNCMD
                    | TPM_RIGHTBUTTON;
                let cmd = TrackPopupMenuEx(menu, flags.0, pt.x, pt.y, owner, None);
                if cmd.as_bool() {
                    chosen = Some(cmd.0 as u32);
                }
            }
            let _ = DestroyMenu(menu);
            if let Some(h) = temp {
                let _ = DestroyWindow(h);
            }
            chosen
        }
    })
}

/// Append `items` to `menu` (submenus recursively).
///
/// # Safety
/// `menu` is a live menu handle owned by this thread.
unsafe fn fill(menu: HMENU, items: &[Item], rtl: bool) {
    for it in items {
        match it {
            Item::Separator => {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            }
            Item::Entry {
                id,
                text,
                checked,
                radio,
                enabled,
            } => {
                let t = wide(text);
                let mut flags = MF_STRING;
                if *checked && !*radio {
                    flags |= MF_CHECKED;
                }
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                let _ = AppendMenuW(menu, flags, *id as usize, PCWSTR(t.as_ptr()));
                if *checked && *radio {
                    // A radio bullet instead of a check mark.
                    let _ = CheckMenuRadioItem(menu, *id, *id, *id, MF_BYCOMMAND.0);
                }
            }
            Item::Submenu {
                text,
                items,
                enabled,
            } => {
                let Ok(sub) = CreatePopupMenu() else {
                    continue;
                };
                fill(sub, items, rtl);
                let t = wide(text);
                let mut flags = MF_STRING | MF_POPUP;
                if !*enabled {
                    flags |= MF_GRAYED;
                }
                if AppendMenuW(menu, flags, sub.0 as usize, PCWSTR(t.as_ptr())).is_err() {
                    let _ = DestroyMenu(sub);
                }
            }
        }
    }
    if rtl {
        // Arabic: items read and submenus cascade right to left (AppendMenuW ignores MFT_RIGHTORDER).
        for pos in 0..GetMenuItemCount(Some(menu)).max(0) as u32 {
            let mut info = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE,
                ..Default::default()
            };
            if GetMenuItemInfoW(menu, pos, true, &mut info).is_ok() {
                info.fType |= MFT_RIGHTORDER | MFT_RIGHTJUSTIFY;
                let _ = SetMenuItemInfoW(menu, pos, true, &info);
            }
        }
    }
}
