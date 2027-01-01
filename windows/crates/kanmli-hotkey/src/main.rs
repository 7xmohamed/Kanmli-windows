//! Small companion for the Kanmli Windows keyboard.
//!
//!   kanmli-hotkey.exe --enable-profile   enable Kanmli under ar-MA (adds only our own TIP)
//!   kanmli-hotkey.exe --disable-profile  remove Kanmli (removes only our own TIP, ar-MA and legacy ar-SA)
//!   kanmli-hotkey.exe --set-letters MODE set the letters layout: french, us or follow
//!   kanmli-hotkey.exe --layout-test      open the keyboard layout test window
//!   kanmli-hotkey.exe --restart-warning  explain what may not work until the next restart
//!   kanmli-hotkey.exe                    register Ctrl+Alt+A to switch to Kanmli
//!
//! No hooks, no registry writes outside InstallLayoutOrTip (the documented Settings API).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod layout_test;

// Kanmli registers under ar-MA (0x1801) so enabling adds no language and no default layout: the
// language already exists in the user's list. The ar-SA string of the first release (0x0401) is
// uninstalled too.
const TIP: &str =
    "1801:{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}";
const LEGACY_TIP_AR_SA: &str =
    "0401:{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}";
const ILOT_UNINSTALL: u32 = 0x1;
const HOTKEY_ID: i32 = 1;
/// MOD_ALT | MOD_CONTROL | MOD_NOREPEAT
const HOTKEY_MODS: u32 = 0x0001 | 0x0002 | 0x4000;
const VK_A: u32 = 0x41;

/// The values of `letters` in `settings.toml` (`french` = AZERTY, `us` = QWERTY, `follow` =
/// whatever Windows Latin keyboard is loaded first).
pub const LETTER_MODES: [&str; 3] = ["follow", "french", "us"];

pub fn valid_letter_mode(mode: &str) -> bool {
    LETTER_MODES.contains(&mode)
}

/// Replace (or add) the `letters` key in the Kanmli settings file text, keeping every other line.
pub fn merged_settings(old: &str, mode: &str) -> String {
    let mut lines: Vec<String> = old
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect();
    let mut found = false;
    for l in &mut lines {
        if let Some((k, _)) = l.split_once('=') {
            if k.trim() == "letters" {
                *l = format!("letters = {mode}");
                found = true;
            }
        }
    }
    if !found {
        lines.push(format!("letters = {mode}"));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Write the chosen layout to `%LOCALAPPDATA%\Kanmli\settings.toml` (atomically).
pub fn set_letters_mode(mode: &str) -> std::io::Result<()> {
    if !valid_letter_mode(mode) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unknown letter mode",
        ));
    }
    let path = kanmli_paths::settings_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let tmp = path.with_extension("toml.kanmli-tmp");
    std::fs::write(&tmp, merged_settings(&old, mode))?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// The layout currently stored in the settings file ("follow" when there is none).
pub fn read_letters_mode() -> String {
    let text = std::fs::read_to_string(kanmli_paths::settings_path()).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            if k.trim() == "letters" && valid_letter_mode(v) {
                return v.to_string();
            }
        }
    }
    "follow".into()
}

fn main() {
    #[cfg(not(windows))]
    eprintln!("kanmli-hotkey runs on Windows only.");
    #[cfg(windows)]
    std::process::exit(win::main());
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{w, PCSTR, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayoutList, RegisterHotKey, UnregisterHotKey, HKL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
        MessageBoxW, PostMessageW, RegisterClassW, UnregisterClassW, WM_HOTKEY,
        WM_INPUTLANGCHANGEREQUEST, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    /// `input.dll!InstallLayoutOrTip`, the API behind Windows Settings → Keyboards.
    fn install_layout_or_tip(item: &str, flags: u32) -> bool {
        type Fn = unsafe extern "system" fn(PCWSTR, u32) -> i32;
        let s: Vec<u16> = item.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: documented export of a system DLL with a NUL-terminated string.
        unsafe {
            let Ok(lib) = LoadLibraryW(w!("input.dll")) else {
                return false;
            };
            let Some(proc) =
                GetProcAddress(lib, PCSTR(c"InstallLayoutOrTip".as_ptr() as *const u8))
            else {
                return false;
            };
            let f: Fn = std::mem::transmute(proc);
            f(PCWSTR(s.as_ptr()), flags) != 0
        }
    }

    /// The HKL of our TSF profile in this session, if loaded.
    fn kanmli_hkl() -> Option<usize> {
        let mut list = [HKL::default(); 64];
        // SAFETY: valid writable buffer; return value bounds the initialized prefix.
        let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) } as usize;
        list[..n.min(list.len())]
            .iter()
            .map(|h| h.0 as usize)
            .find(|h| {
                let langid = (*h & 0xFFFF) as u16;
                // TSF profiles are identified by their CLSID/profile GUID, not the low KLID;
                // the high word of the HKL is the language (ar-SA = 0x0401).
                langid == 0x1801
            })
    }

    pub fn main() -> i32 {
        let args: Vec<String> = std::env::args().collect();
        let arg = args.get(1).map(String::as_str).unwrap_or("");
        match arg {
            "--enable-profile" => {
                // Enabling under ar-MA (a language the user usually already has) adds only the
                // TIP: Windows creates no language and pulls in no default layout. The legacy
                // ar-SA registration of the first release is removed so old installs upgrade
                // cleanly.
                let enabled = install_layout_or_tip(TIP, 0);
                install_layout_or_tip(LEGACY_TIP_AR_SA, ILOT_UNINSTALL);
                i32::from(!enabled)
            }
            "--disable-profile" => {
                let removed = install_layout_or_tip(TIP, ILOT_UNINSTALL);
                install_layout_or_tip(LEGACY_TIP_AR_SA, ILOT_UNINSTALL);
                i32::from(!removed)
            }
            "--set-letters" => {
                let mode = args.get(2).map(String::as_str).unwrap_or("");
                match set_letters_mode(mode) {
                    Ok(()) => 0,
                    Err(_) => 1,
                }
            }
            "--layout-test" => layout_test::run(),
            "--restart-warning" => {
                // SAFETY: plain MessageBoxW with static NUL-terminated strings.
                unsafe {
                    let _ = MessageBoxW(
                        None,
                        w!("Kanmli is installed. Apps that are already open load the new keyboard after a restart or sign-out."),
                        w!("Kanmli"),
                        windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(0x40),
                    );
                }
                0
            }
            _ => hotkey_loop(),
        }
    }

    fn hotkey_loop() -> i32 {
        // SAFETY: static class name and window procedure.
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                lpszClassName: w!("Kanmli_Hotkey"),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return 1;
            }
            let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("Kanmli_Hotkey"),
                w!("Kanmli"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            ) else {
                let _ = UnregisterClassW(w!("Kanmli_Hotkey"), None);
                return 1;
            };
            if hwnd.is_invalid() {
                let _ = UnregisterClassW(w!("Kanmli_Hotkey"), None);
                return 1;
            }
            let _ = RegisterHotKey(
                Some(hwnd),
                HOTKEY_ID,
                windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS(HOTKEY_MODS),
                VK_A,
            );
            let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = DispatchMessageW(&msg);
            }
            let _ = UnregisterHotKey(Some(hwnd), HOTKEY_ID);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            let _ = UnregisterClassW(w!("Kanmli_Hotkey"), None);
        }
        0
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_HOTKEY && wparam.0 as i32 == HOTKEY_ID {
            if let Some(hkl) = kanmli_hkl() {
                let mut gti = windows::Win32::UI::WindowsAndMessaging::GUITHREADINFO {
                    cbSize: std::mem::size_of::<
                        windows::Win32::UI::WindowsAndMessaging::GUITHREADINFO,
                    >() as u32,
                    ..Default::default()
                };
                // SAFETY: valid GUITHREADINFO buffer for the foreground thread (0).
                let _ = windows::Win32::UI::WindowsAndMessaging::GetGUIThreadInfo(0, &mut gti);
                let target = if !gti.hwndActive.is_invalid() {
                    windows::Win32::UI::WindowsAndMessaging::GetAncestor(
                        gti.hwndActive,
                        windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
                    )
                } else {
                    GetForegroundWindow()
                };
                if !target.is_invalid() {
                    // SAFETY: standard message to a top-level window, no setting changes.
                    let _ = PostMessageW(
                        Some(target),
                        WM_INPUTLANGCHANGEREQUEST,
                        WPARAM(0),
                        LPARAM(hkl as isize),
                    );
                }
            }
            return LRESULT(0);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_merge_keeps_other_keys() {
        let old = "dialect = darija\nletters = french\nlearning = true\n";
        assert_eq!(
            merged_settings(old, "us"),
            "dialect = darija\nletters = us\nlearning = true\n"
        );
        assert_eq!(
            merged_settings("dialect = darija\n", "french"),
            "dialect = darija\nletters = french\n"
        );
        assert_eq!(merged_settings("", "follow"), "letters = follow\n");
        assert_eq!(
            merged_settings("letters=us\n\ntheme = dark\n", "follow"),
            "letters = follow\ntheme = dark\n"
        );
    }

    #[test]
    fn letter_modes_are_validated() {
        assert!(valid_letter_mode("french"));
        assert!(valid_letter_mode("us"));
        assert!(valid_letter_mode("follow"));
        assert!(!valid_letter_mode(""));
        assert!(!valid_letter_mode("azerty"));
        assert!(set_letters_mode("nope").is_err());
    }
}
