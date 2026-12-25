//! Input-indicator button: left click switches to the Windows Latin keyboard; right click opens
//! Kanmli's small menu (`traymenu`). Uses documented TSF `ITfLangBarItemButton` only.

use crate::traymenu::{self, Item};
use crate::win::dll;
use crate::win::dll::CLSID_KANMLI_TIP;
use crate::win::guard::guard;
use crate::win::service::TextService;
use std::cell::RefCell;
use windows::core::{implement, w, IUnknown, Interface, Ref, BOOL, BSTR, GUID, PCWSTR};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HWND, POINT, RECT};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{
    ITfLangBarItem, ITfLangBarItemButton, ITfLangBarItemButton_Impl, ITfLangBarItemSink,
    ITfLangBarItem_Impl, ITfMenu, ITfSource, ITfSource_Impl, TfLBIClick, GUID_LBI_INPUTMODE,
    TF_LANGBARITEMINFO, TF_LBI_CLK_LEFT, TF_LBI_CLK_RIGHT, TF_LBI_ICON, TF_LBI_STYLE_BTN_BUTTON,
    TF_LBI_STYLE_SHOWNINTRAY, TF_LBI_TEXT, TF_LBI_TOOLTIP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow,
    GetMenuItemCount, GetMenuItemInfoW, GetSystemMetrics, LoadImageW, SetMenuItemInfoW,
    TrackPopupMenuEx, HICON, HMENU, IMAGE_ICON, LR_DEFAULTCOLOR, MENUITEMINFOW, MFT_RIGHTJUSTIFY,
    MFT_RIGHTORDER, MF_BYCOMMAND, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MIIM_FTYPE, SM_CXSMICON, TPMPARAMS, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TPM_TOPALIGN, TPM_VERTICAL, WINDOW_EX_STYLE, WS_POPUP,
};

const IDI_BRAND: u16 = 101;
const SINK_COOKIE: u32 = 0x7433;

/// What the text service provides to the input indicator.
pub trait TrayOwner {
    /// The menu items, plus whether settings can be written in this process.
    fn tray_menu(&self) -> Option<(Vec<Item>, bool)>;
    fn tray_windows_latin(&self);
    fn tray_command(&self, cmd: u32);
    fn tray_secure(&self) -> bool;
}

fn arabic_ui() -> bool {
    // SAFETY: no preconditions.
    (unsafe { GetUserDefaultUILanguage() } & 0x3ff) == 0x01
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[implement(ITfLangBarItemButton, ITfLangBarItem, ITfSource)]
pub struct ModeButton {
    owner: RefCell<Option<IUnknown>>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
}

impl ModeButton {
    pub fn new(owner: IUnknown) -> Self {
        Self {
            owner: RefCell::new(Some(owner)),
            sink: RefCell::new(None),
        }
    }

    fn with_owner<R>(&self, f: impl FnOnce(&dyn TrayOwner) -> R) -> Option<R> {
        let owner = self.owner.borrow().clone()?;
        let service = owner.cast_object_ref::<TextService>().ok()?;
        Some(f(service))
    }
}

impl ModeButton_Impl {
    pub fn detach(&self) {
        self.owner.borrow_mut().take();
        self.sink.borrow_mut().take();
    }

    pub fn refresh(&self) {
        let sink = self.sink.borrow().clone();
        if let Some(sink) = sink {
            // SAFETY: plain COM call; no borrow is held (the indicator calls GetIcon back).
            unsafe {
                let _ = sink.OnUpdate(TF_LBI_ICON | TF_LBI_TOOLTIP | TF_LBI_TEXT);
            }
        }
    }

    fn show_menu(&self, pt: &POINT, area: Option<RECT>) {
        let Some((items, can_write)) = self.with_owner(|o| o.tray_menu()).flatten() else {
            return;
        };
        let rtl = arabic_ui();
        // SAFETY: menus and (maybe) a window created and destroyed on this thread.
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            fill(menu, &items, rtl);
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
            if !owner.is_invalid() {
                let params = area.map(|r| TPMPARAMS {
                    cbSize: std::mem::size_of::<TPMPARAMS>() as u32,
                    rcExclude: r,
                });
                let flags = TPM_LEFTALIGN
                    | TPM_TOPALIGN
                    | TPM_VERTICAL
                    | TPM_NONOTIFY
                    | TPM_RETURNCMD
                    | TPM_RIGHTBUTTON;
                let cmd = TrackPopupMenuEx(
                    menu,
                    flags.0,
                    pt.x,
                    pt.y,
                    owner,
                    params.as_ref().map(|p| p as *const TPMPARAMS),
                );
                if (cmd.as_bool() && can_write)
                    || cmd.0 as u32 == traymenu::CMD_ABOUT
                    || cmd.0 as u32 == traymenu::CMD_WINDOWS_LATIN
                {
                    self.select(cmd.0 as u32);
                }
            }
            let _ = DestroyMenu(menu);
            if let Some(h) = temp {
                let _ = DestroyWindow(h);
            }
        }
    }

    fn select(&self, cmd: u32) {
        if cmd == traymenu::CMD_WINDOWS_LATIN {
            let _ = self.with_owner(|o| o.tray_windows_latin());
        } else {
            let _ = self.with_owner(|o| o.tray_command(cmd));
        }
    }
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

impl ITfLangBarItem_Impl for ModeButton_Impl {
    fn GetInfo(&self, pinfo: *mut TF_LANGBARITEMINFO) -> windows::core::Result<()> {
        guard(Err(E_FAIL.into()), || {
            if pinfo.is_null() {
                return Err(E_INVALIDARG.into());
            }
            let mut info = TF_LANGBARITEMINFO {
                clsidService: CLSID_KANMLI_TIP,
                guidItem: GUID_LBI_INPUTMODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
                ulSort: 0,
                szDescription: [0; 32],
            };
            for (d, c) in info.szDescription.iter_mut().zip("Kanmli".encode_utf16()) {
                *d = c;
            }
            // SAFETY: the caller passes a writable TF_LANGBARITEMINFO (checked non-null above).
            unsafe { pinfo.write(info) };
            Ok(())
        })
    }
    fn GetStatus(&self) -> windows::core::Result<u32> {
        guard(Ok(0), || Ok(0))
    }
    fn Show(&self, _fshow: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
    fn GetTooltipString(&self) -> windows::core::Result<BSTR> {
        guard(Err(E_FAIL.into()), || Ok(BSTR::from("Kanmli")))
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(
        &self,
        click: TfLBIClick,
        pt: &POINT,
        prcarea: *const RECT,
    ) -> windows::core::Result<()> {
        guard(Ok(()), || {
            if click == TF_LBI_CLK_LEFT {
                let _ = self.with_owner(|o| o.tray_windows_latin());
            } else if click == TF_LBI_CLK_RIGHT {
                // SAFETY: the area pointer is null or points to a RECT for the duration of the call.
                let area = unsafe { prcarea.as_ref().copied() };
                self.show_menu(pt, area);
            }
            Ok(())
        })
    }
    fn InitMenu(&self, _pmenu: Ref<'_, ITfMenu>) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnMenuSelect(&self, wid: u32) -> windows::core::Result<()> {
        guard(Ok(()), || {
            self.select(wid);
            Ok(())
        })
    }
    fn GetIcon(&self) -> windows::core::Result<HICON> {
        guard(Err(E_FAIL.into()), || {
            let secure = self.with_owner(|o| o.tray_secure()).unwrap_or(false);
            // SAFETY: GetSystemMetrics has no preconditions.
            let small = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
            let size = if secure { small * 5 / 4 } else { small };
            // SAFETY: loads an icon resource of this DLL; a new icon, which the caller destroys.
            let h = unsafe {
                LoadImageW(
                    Some(dll::module_handle()),
                    PCWSTR(IDI_BRAND as usize as *const u16),
                    IMAGE_ICON,
                    size,
                    size,
                    LR_DEFAULTCOLOR,
                )
            }?;
            Ok(HICON(h.0))
        })
    }
    fn GetText(&self) -> windows::core::Result<BSTR> {
        guard(Err(E_FAIL.into()), || Ok(BSTR::from("Kanmli")))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    fn AdviseSink(&self, riid: *const GUID, punk: Ref<'_, IUnknown>) -> windows::core::Result<u32> {
        guard(Err(E_FAIL.into()), || {
            // SAFETY: riid is a valid GUID pointer supplied by the caller.
            if riid.is_null() || unsafe { *riid } != ITfLangBarItemSink::IID {
                return Err(windows::Win32::System::Ole::CONNECT_E_CANNOTCONNECT.into());
            }
            let sink: ITfLangBarItemSink = punk.ok()?.cast()?;
            *self.sink.borrow_mut() = Some(sink);
            Ok(SINK_COOKIE)
        })
    }
    fn UnadviseSink(&self, dwcookie: u32) -> windows::core::Result<()> {
        guard(Ok(()), || {
            if dwcookie != SINK_COOKIE {
                return Err(windows::Win32::System::Ole::CONNECT_E_NOCONNECTION.into());
            }
            self.sink.borrow_mut().take();
            Ok(())
        })
    }
}

/// `ITfLangBarItem` for `ITfLangBarItemMgr::AddItem` / `RemoveItem`.
pub fn as_item(button: &ITfLangBarItemButton) -> Option<ITfLangBarItem> {
    button.cast().ok()
}
