//! `kanmli-hotkey.exe --layout-test`: pick the keyboard layout and try it.
//!
//! A plain Win32 window (no extra dependencies): three choices (AZERTY, QWERTY, automatic) and a
//! RichEdit box where the user switches to Kanmli with Win+Space and types a test word. Saving
//! writes `letters = ...` into settings.toml, which the TIP reloads at the next word.

use super::{read_letters_mode, set_letters_mode};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetStockObject, GetSysColorBrush, SetBkMode, COLOR_BTNFACE, DEFAULT_GUI_FONT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassW, SendMessageW, ShowWindow, TranslateMessage, UnregisterClassW,
    BM_SETCHECK, BN_CLICKED, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, ES_AUTOVSCROLL, ES_MULTILINE,
    HMENU, IDC_ARROW, MSG, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_GROUP,
    WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE, WS_VSCROLL,
};

const BM_GETCHECK: u32 = 0x00F0;
const BST_CHECKED: isize = 1;

const RADIO_FRENCH: i32 = 101;
const RADIO_US: i32 = 102;
const RADIO_FOLLOW: i32 = 103;
const BUTTON_SAVE: i32 = 110;
const BUTTON_CLEAR: i32 = 111;
const BUTTON_CLOSE: i32 = 112;
const STATUS_ID: i32 = 120;
const EDIT_ID: i32 = 121;

fn child(
    parent: HWND,
    class: PCWSTR,
    text: PCWSTR,
    style: u32,
    rect: (i32, i32, i32, i32),
    id: usize,
    font: windows::Win32::Graphics::Gdi::HFONT,
) -> HWND {
    let (x, y, width, height) = rect;
    // SAFETY: all arguments are valid static strings or handles for this thread's window.
    unsafe {
        let hwnd = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            class,
            text,
            windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(style),
            x,
            y,
            width,
            height,
            Some(parent),
            Some(HMENU(id as *mut core::ffi::c_void)),
            None,
            None,
        )
        .unwrap_or_default();
        if !hwnd.is_invalid() && !font.0.is_null() {
            let _ = SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        hwnd
    }
}

fn radio(hwnd: HWND, id: i32, label: PCWSTR) -> HWND {
    let font = unsafe { windows::Win32::Graphics::Gdi::HFONT(GetStockObject(DEFAULT_GUI_FONT).0) };
    // The first radio opens the group (WS_GROUP); the rest share it.
    let style = WS_CHILD.0
        | WS_VISIBLE.0
        | (BS_AUTORADIOBUTTON as u32)
        | if id == RADIO_FRENCH { WS_GROUP.0 } else { 0 };
    child(
        hwnd,
        w!("BUTTON"),
        label,
        style,
        (24, 70 + (id - RADIO_FRENCH) * 30, 560, 24),
        id as usize,
        font,
    )
}

fn set_checked(hwnd: HWND) {
    // SAFETY: BM_SETCHECK on a child control of our window.
    unsafe {
        let _ = SendMessageW(
            hwnd,
            BM_SETCHECK,
            Some(WPARAM(BST_CHECKED as usize)),
            Some(LPARAM(0)),
        );
    }
}

fn save_and_report(hwnd: HWND) -> bool {
    if hwnd.is_invalid() {
        return false;
    }
    // SAFETY: BM_GETCHECK on our three radio buttons and WM_SETTEXT on the status label.
    let checked = |id: i32| unsafe {
        let r =
            windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(hwnd), id).unwrap_or_default();
        !r.is_invalid()
            && SendMessageW(r, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == BST_CHECKED
    };
    let mode = if checked(RADIO_FRENCH) {
        "french"
    } else if checked(RADIO_US) {
        "us"
    } else {
        "follow"
    };
    let ok = set_letters_mode(mode).is_ok();
    let msg = if ok {
        match mode {
            "french" => "Saved: French (AZERTY). Type the test word again above.",
            "us" => "Saved: US (QWERTY). Type the test word again above.",
            _ => "Saved: automatic (follows your Windows keyboard). Type again above.",
        }
    } else {
        "Could not write the settings file. Check your permissions and try again."
    };
    let wide: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: NUL-terminated string for the duration of the call.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetDlgItemTextW(
            hwnd,
            STATUS_ID,
            PCWSTR(wide.as_ptr()),
        );
    }
    ok
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => LRESULT(0),
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if code == BN_CLICKED {
                match id {
                    BUTTON_SAVE => {
                        save_and_report(hwnd);
                    }
                    BUTTON_CLEAR => {
                        // SAFETY: clearing the RichEdit control's text.
                        let edit = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(
                            Some(hwnd),
                            EDIT_ID,
                        )
                        .unwrap_or_default();
                        if !edit.is_invalid() {
                            let empty: Vec<u16> = vec![0];
                            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                                edit,
                                PCWSTR(empty.as_ptr()),
                            );
                            let _ = SetFocus(Some(edit));
                        }
                    }
                    BUTTON_CLOSE => {
                        let _ = DestroyWindow(hwnd);
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(lparam.0 as *mut core::ffi::c_void);
            let _ = SetBkMode(hdc, TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() -> i32 {
    // SAFETY (whole function): plain Win32 window setup on this thread.
    unsafe {
        let _ = LoadLibraryW(w!("msftedit.dll"));
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("Kanmli_LayoutTest");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(windows::Win32::Graphics::Gdi::COLOR_BTNFACE),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return 1;
        }
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            class,
            w!("Kanmli keyboard layout test"),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
            windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
            620,
            480,
            None,
            None,
            Some(hinstance.into()),
            None,
        ) else {
            let _ = UnregisterClassW(class, Some(hinstance.into()));
            return 1;
        };
        let font = windows::Win32::Graphics::Gdi::HFONT(GetStockObject(DEFAULT_GUI_FONT).0);
        let bold = font;

        child(
            hwnd,
            w!("STATIC"),
            w!("Which letters does your keyboard type?\r\nKanmli turns Latin letters you type into Arabic. Pick the layout that matches your keys."),
            WS_CHILD.0 | WS_VISIBLE.0,
            (24, 12, 560, 50),
            0,
            bold,
        );
        radio(
            hwnd,
            RADIO_FRENCH,
            w!("French (AZERTY) - digits 1234567890 on the top row without Shift"),
        );
        radio(
            hwnd,
            RADIO_US,
            w!("US / UK (QWERTY) - digits 1234567890 on the top row"),
        );
        radio(
            hwnd,
            RADIO_FOLLOW,
            w!("Automatic - follow my Windows keyboard"),
        );

        let current = read_letters_mode();
        let pick = match current.as_str() {
            "french" => RADIO_FRENCH,
            "us" => RADIO_US,
            _ => RADIO_FOLLOW,
        };
        if let Ok(r) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(hwnd), pick) {
            set_checked(r);
        }

        child(
            hwnd,
            w!("STATIC"),
            w!("Try it: press Win+Space to switch to Arabic (Morocco) - Kanmli, click the box, and type: wach 3ndek"),
            WS_CHILD.0 | WS_VISIBLE.0,
            (24, 164, 560, 38),
            0,
            bold,
        );

        let edit = child(
            hwnd,
            w!("RICHEDIT50W"),
            w!(""),
            WS_CHILD.0
                | WS_VISIBLE.0
                | WS_BORDER.0
                | WS_VSCROLL.0
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32,
            (24, 206, 560, 120),
            EDIT_ID as usize,
            font,
        );
        let _ = edit;

        child(
            hwnd,
            w!("STATIC"),
            w!("Expected in Arabic: واش عندك  (If you get zqch or wrong letters, pick the other layout and press Save.)"),
            WS_CHILD.0 | WS_VISIBLE.0,
            (24, 334, 560, 38),
            STATUS_ID as usize,
            font,
        );

        let mk_button = |text: PCWSTR, x: i32, id: i32, def: bool| {
            child(
                hwnd,
                w!("BUTTON"),
                text,
                WS_CHILD.0
                    | WS_VISIBLE.0
                    | (if def {
                        BS_DEFPUSHBUTTON as u32
                    } else {
                        windows::Win32::UI::WindowsAndMessaging::BS_PUSHBUTTON as u32
                    }),
                (x, 382, 150, 32),
                id as usize,
                font,
            )
        };
        mk_button(w!("Save"), 24, BUTTON_SAVE, true);
        mk_button(w!("Clear test box"), 190, BUTTON_CLEAR, false);
        mk_button(w!("Close"), 380, BUTTON_CLOSE, false);

        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            let _ = DispatchMessageW(&msg);
        }
        let _ = UnregisterClassW(class, Some(hinstance.into()));
    }
    0
}
