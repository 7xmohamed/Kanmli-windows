//! The Kanmli TSF text service.
//!
//! Host-process safety (inherited from the vendored Type3arabi keyboard):
//! - all state lives in one `RefCell<State>` borrowed only for short stretches with no TSF calls;
//! - every COM method is wrapped in `guard()`; after a panic the TIP enters safe passthrough;
//! - document edits happen only inside edit sessions (`DocOp` + `apply`), queued in request order;
//! - no global hooks, no direct default-input-method registry writes, no network, no typed text logs.

use crate::anchor;
use crate::ids::{GUID_PRESERVED_SWITCH, REINJECT_MAGIC};
use crate::keyrouter::{classify, classify_scopes, Action, ContextMode, Decision, Key, ScopeClass};
use crate::settings::{Dialect, Letters, Settings, Theme};
use crate::traymenu::{self, Effect};
use crate::win::compose::EditSession;
use crate::win::context::{evaluate_context_mode, input_scopes};
use crate::win::display::{DisplayAttributeInfo, EnumDisplayAttributeInfo, GUID_ATTR_INPUT};
use crate::win::dll::{self, add_object, release_object};
use crate::win::guard::{guard, is_disabled};
use crate::win::keys::{follow_hint, translate_key};
use crate::win::menu;
use kanmli_core::api::{CandidateList, CommitInfo, LearnedItem};
use kanmli_core::{
    Kanmli, KANMLI_ENTER, KANMLI_PICK, KANMLI_PUNCT, KANMLI_RAW, KANMLI_RAW_SPACE, KANMLI_SPACE,
};
use kanmli_ui::{
    Footer, ListModel, PopupEvent, PopupModel, PopupWindow, Row, RowMarker, Theme as UiTheme,
};
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{implement, Interface, BOOL, GUID};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, MonitorFromPoint, MONITOR_DEFAULTTONULL};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, IEnumTfDisplayAttributeInfo, ITfCategoryMgr, ITfComposition,
    ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfContextComposition, ITfContextView,
    ITfDisplayAttributeInfo, ITfDisplayAttributeProvider, ITfDisplayAttributeProvider_Impl,
    ITfDocumentMgr, ITfEditRecord, ITfEditSession, ITfFnConfigure, ITfFnConfigure_Impl,
    ITfFunction_Impl, ITfInsertAtSelection, ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr,
    ITfRange, ITfSource, ITfTextEditSink, ITfTextEditSink_Impl, ITfTextInputProcessor,
    ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl, ITfTextInputProcessor_Impl,
    ITfTextLayoutSink, ITfTextLayoutSink_Impl, ITfThreadFocusSink, ITfThreadFocusSink_Impl,
    ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl, TfLayoutCode,
    GUID_PROP_ATTRIBUTE, TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START, TF_DEFAULT_SELECTION,
    TF_ES_ASYNC, TF_ES_READWRITE, TF_ES_SYNC, TF_IAS_QUERYONLY, TF_INVALID_COOKIE, TF_SELECTION,
    TF_SELECTIONSTYLE, TF_TMAE_SECUREMODE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, GetMessageExtraInfo,
    GetMessageTime, MessageBoxW, PostMessageW, GA_ROOT, GUITHREADINFO, IDOK, MB_OKCANCEL,
    WM_INPUTLANGCHANGEREQUEST,
};
use windows_core::IUnknownImpl;

const PASS: Decision = Decision {
    eat: false,
    action: Action::Pass,
};
const COLLAPSED_COUNT: usize = 5;
const HISTORY_WINDOW: Duration = Duration::from_secs(120);
const HISTORY_SIZE: usize = 8;
const RELAYOUT_BUDGET: u8 = 8;

// ---------------------------------------------------------------------------------------------
// Process-wide Kanmli engine (one handle, shared by every TextService in this process)

static KANMLI: OnceLock<Mutex<usize>> = OnceLock::new();

/// Run `f` on the process-wide `Kanmli` handle with a short-held lock. Never call TSF inside `f`.
fn with_kanmli<R>(f: impl FnOnce(&mut Kanmli) -> R) -> Option<R> {
    let mutex = KANMLI.get_or_init(|| Mutex::new(0));
    let guard = mutex.lock().ok()?;
    if *guard == 0 {
        return None;
    }
    // SAFETY: `*guard` is a pointer from `kanmli_open` (Box::into_raw), never freed while the
    // process lives, and only accessed while holding `mutex`.
    let kn = unsafe { &mut *(*guard as *mut Kanmli) };
    Some(f(kn))
}

fn init_kanmli(settings: &Settings) -> bool {
    let mutex = KANMLI.get_or_init(|| Mutex::new(0));
    let Ok(mut slot) = mutex.lock() else {
        return false;
    };
    if *slot != 0 {
        return true;
    }
    let mut candidates = Vec::new();
    if let Some(dir) = dll::dll_path().as_deref().and_then(|p| p.parent()) {
        candidates.push(dir.join(kanmli_paths::DATA_FILE_NAME));
        candidates.push(dir.join(kanmli_paths::DEFAULT_WORDS_NAME));
        if let Some(up) = dir.parent() {
            candidates.push(up.join(kanmli_paths::DATA_FILE_NAME));
            candidates.push(up.join(kanmli_paths::DEFAULT_WORDS_NAME));
        }
    }
    candidates.push(kanmli_paths::data_file_path());
    let model = candidates.iter().find(|p| {
        p.file_name()
            .is_some_and(|n| n == kanmli_paths::DATA_FILE_NAME)
            && p.exists()
    });
    let Some(model) = model else {
        kanmli_paths::log_error("type3arabi.dat missing; Kanmli stays in passthrough");
        return false;
    };
    let user_dir = kanmli_paths::user_store_dir();
    let _ = std::fs::create_dir_all(&user_dir);
    let m = match std::ffi::CString::new(model.to_string_lossy().as_bytes()) {
        Ok(m) => m,
        Err(_) => return false,
    };
    let u = std::ffi::CString::new(user_dir.to_string_lossy().as_bytes()).ok();
    // SAFETY: both strings are NUL-terminated UTF-8 (lossy on invalid paths).
    let ptr = unsafe {
        kanmli_core::kanmli_open(
            m.as_ptr(),
            u.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
        )
    };
    if ptr.is_null() {
        kanmli_paths::log_error("Kanmli engine could not open the model; passthrough");
        return false;
    }
    // SAFETY: `ptr` came from `kanmli_open`, is live, and is only used while holding `mutex`.
    let kn = unsafe { &mut *ptr };
    kn.choose_dialect(settings.dialect.0);
    kn.set_learning_enabled(settings.learning);
    let words = candidates.iter().find(|p| {
        p.file_name()
            .is_some_and(|n| n == kanmli_paths::DEFAULT_WORDS_NAME)
            && p.exists()
    });
    if let Some(p) = words {
        kn.set_default_words_file(Some(p));
    }
    // Local UTC offset for the per-day score (GetTimeZoneInformation bias is minutes west of UTC).
    let mut tzi = windows::Win32::System::Time::TIME_ZONE_INFORMATION::default();
    // SAFETY: valid writable TIME_ZONE_INFORMATION buffer.
    if unsafe { windows::Win32::System::Time::GetTimeZoneInformation(&mut tzi) } != 0xFFFFFFFF {
        kn.set_local_utc_offset(-tzi.Bias * 60);
    }
    *slot = ptr as usize;
    true
}

/// Clear the process-wide learning store (the tray menu's "Forget everything I learned" does the
/// same). Used by the TSF host harness so scenarios start from the stock ranking; the keyboard
/// itself calls it only from that menu item.
pub fn harness_forget() {
    if let Some(ok) = with_kanmli(|kn| {
        kn.forget_all();
        kn.flush_store(Duration::from_millis(200))
    }) {
        if !ok {
            kanmli_paths::log_error("harness_forget: the learning store did not flush in time");
        }
    }
}

/// Compact state of the process-wide TIP engine for the TSF host harness (diagnostics only;
/// shows the Latin being typed, never committed text).
pub fn harness_state() -> String {
    with_kanmli(|kn| {
        let list = kn.list();
        format!(
            "composing={} raw={:?} sel={}",
            !list.is_empty(),
            list.raw,
            list.sel
        )
    })
    .unwrap_or_else(|| "engine=none".into())
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn sanitize_settings(settings: &mut Settings, kn: &mut Kanmli) {
    kn.choose_dialect(settings.dialect.0);
    kn.set_learning_enabled(settings.learning);
}

fn reload_settings(s: &mut State) -> bool {
    let (settings, mtime) = Settings::load();
    if mtime == s.settings_mtime {
        return false;
    }
    let changed = settings != s.settings;
    s.settings = settings.clone();
    s.settings_mtime = mtime;
    if changed {
        with_kanmli(|kn| sanitize_settings(&mut s.settings, kn));
    }
    changed
}

fn save_settings(s: &mut State) {
    s.settings_mtime = s.settings.save();
    with_kanmli(|kn| sanitize_settings(&mut s.settings, kn));
}

fn is_arabic_letter(c: char) -> bool {
    ('\u{0621}'..='\u{064A}').contains(&c)
        || ('\u{064B}'..='\u{0652}').contains(&c)
        || ('\u{0671}'..='\u{06D3}').contains(&c)
        || c == '\u{0640}'
}

fn is_arabic_word(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_arabic_letter)
}

// ---------------------------------------------------------------------------------------------
// State

/// The word last committed, for Backspace re-edit (Composer.swift `Anchor`).
#[derive(Clone, Debug)]
struct ReEditAnchor {
    key: String,
    latin: String,
    word: String,
    trailing_space: bool,
    rank: usize,
}

/// A word committed recently, for learning from corrections (Composer.swift `Recent`).
#[derive(Clone, Debug)]
struct Recent {
    key: String,
    original: String,
    word: String,
    /// UTF-16 offset of the first character in the document.
    start: usize,
    time: Instant,
    edited_at: Option<Instant>,
}

impl Recent {
    fn length(&self) -> usize {
        self.word.encode_utf16().count()
    }
}

pub struct State {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    secure_mode: bool,
    settings_allowed: bool,
    cookie_thread_mgr: u32,
    cookie_thread_focus: u32,
    key_sink: bool,
    attr_input: i32,
    settings: Settings,
    settings_mtime: Option<SystemTime>,
    /// Snapshot of the current candidate list (kept in sync with `kanmli-core`).
    list: CandidateList,
    selected: usize,
    expanded: bool,
    /// Arrow/Tab moved the highlight: Space is then an explicit pick.
    navigated: bool,
    /// Typing 1-2 Latin characters touching an Arabic word: offer letters, not words.
    letter_mode: bool,
    letter_pos: u32,
    last_arabic: bool,
    anchor: Option<ReEditAnchor>,
    history: Vec<Recent>,
    reopened: Option<Recent>,
    erased: Option<Recent>,
    /// Document UTF-16 offset to re-read at the next event (after an edit inside a word).
    pending_check: Option<usize>,
    /// Caret offset right after a joiner (ال, و): the next word attaches, no letter mode.
    joiner_end: Option<usize>,
    composition: Option<ITfComposition>,
    context: Option<ITfContext>,
    comp_ctx: Option<ITfContext>,
    eaten: [bool; 256],
    popup: Option<PopupWindow>,
    text_rect: RECT,
    rect_known: bool,
    owner_hwnd: HWND,
    edit_sink: Option<(ITfContext, u32)>,
    layout_sink: u32,
    scope: (usize, ScopeClass),
    scope_stamp: (usize, usize, isize, i32),
}

impl State {
    fn composing(&self) -> bool {
        !self.list.is_empty()
    }
    fn choice_count(&self) -> usize {
        self.list.choice_count()
    }
    fn preview_text(&self) -> String {
        // Kanmli keeps the typed Latin underlined while the candidate list is open.
        self.list.raw.clone()
    }
    fn preview_op(&self) -> DocOp {
        DocOp::Preview
    }
    fn dialect_badge(&self) -> String {
        if self.settings.dialect == Dialect::AUTOMATIC {
            let name = match self.list.dialect.as_str() {
                "MAG" => "دارجة",
                "MSA" => "فصحى",
                "EGY" => "مصري",
                "LEV" => "شامي",
                "GLF" => "خليجي",
                "IRQ" => "عراقي",
                other => other,
            };
            format!("تلقائي ({name}) · Automatic")
        } else {
            self.settings.dialect.badge()
        }
    }
    fn popup_model(&self) -> PopupModel {
        let total = self.list.items.len();
        let limit = if self.expanded {
            total
        } else {
            total.min(COLLAPSED_COUNT)
        };
        let rows = self.list.items[..limit]
            .iter()
            .map(|c| Row {
                text: c.text.clone(),
                marker: match c.kind.as_str() {
                    "Completion" => RowMarker::Completion,
                    "Custom" | "Letter" => RowMarker::Custom,
                    "RawLatin" => RowMarker::RawLatin,
                    _ => RowMarker::None,
                },
                rtl: c.kind != "RawLatin",
            })
            .collect();
        PopupModel::List(ListModel {
            latin: self.list.raw.clone(),
            badge: Some(self.dialect_badge()),
            rows,
            highlighted: self.selected.min(limit.saturating_sub(1)),
            footer: Footer::Hints,
            // The settings tab (gear) in the header opens the Kanmli menu; the taskbar shows only
            // the Windows language indicator.
            settings: self.settings_allowed,
        })
    }
}

/// What was committed, for learning from a later correction.
#[derive(Clone, Debug)]
struct CommitMeta {
    key: String,
    word: String,
    arabic: bool,
}

/// A document change, executed inside an edit session by `apply`.
enum DocOp {
    /// Show the current composing Latin (starts the composition if needed) and place the popup.
    Preview,
    /// Replace the composition with `text`, end it, then insert `suffix`.
    Commit {
        text: Vec<u16>,
        suffix: Vec<u16>,
        meta: Option<CommitMeta>,
    },
    /// End the composition keeping its text (focus change, deactivation).
    Finalize,
    /// Re-read the composition's screen rectangle and move the popup.
    Relayout,
    /// Insert text at the caret (no composition); `check` re-reads an edited word for learning.
    Insert { text: Vec<u16>, check: bool },
    /// Backspace undo right after a commit.
    ReEdit { expect: Vec<u16> },
}

// ---------------------------------------------------------------------------------------------
// COM object

#[implement(
    ITfTextInputProcessor,
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfKeyEventSink,
    ITfTextEditSink,
    ITfTextLayoutSink,
    ITfCompositionSink,
    ITfDisplayAttributeProvider,
    ITfFnConfigure
)]
pub struct TextService {
    state: RefCell<State>,
    pending: Rc<Cell<u32>>,
    terminated: Cell<bool>,
    cleaned_up: Cell<bool>,
    in_edit: Rc<Cell<bool>>,
    relayout_queued: Rc<Cell<bool>>,
    layout_settled: Cell<bool>,
    relayout_budget: Cell<u8>,
}

struct PendingToken(Rc<Cell<u32>>);
impl PendingToken {
    fn arm(counter: &Rc<Cell<u32>>) -> Self {
        counter.set(counter.get() + 1);
        PendingToken(counter.clone())
    }
}
impl Drop for PendingToken {
    fn drop(&mut self) {
        self.0.set(self.0.get().saturating_sub(1));
    }
}
struct ClearOnDrop(Rc<Cell<bool>>);
impl Drop for ClearOnDrop {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

fn diag(msg: &str) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNT: AtomicU32 = AtomicU32::new(0);
    if COUNT.fetch_add(1, Ordering::Relaxed) < 20 {
        kanmli_paths::log_error(msg);
    }
}

fn same_object(a: &ITfContext, b: &ITfContext) -> bool {
    let (Ok(a), Ok(b)) = (
        a.cast::<windows::core::IUnknown>(),
        b.cast::<windows::core::IUnknown>(),
    ) else {
        return false;
    };
    a.as_raw() == b.as_raw()
}

impl TextService {
    pub fn new() -> windows::core::Result<Self> {
        let (settings, settings_mtime) = Settings::load();
        add_object();
        Ok(Self {
            state: RefCell::new(State {
                thread_mgr: None,
                client_id: 0,
                secure_mode: false,
                settings_allowed: false,
                cookie_thread_mgr: TF_INVALID_COOKIE,
                cookie_thread_focus: TF_INVALID_COOKIE,
                key_sink: false,
                attr_input: 0,
                settings,
                settings_mtime,
                list: CandidateList::default(),
                selected: 0,
                expanded: false,
                navigated: false,
                letter_mode: false,
                letter_pos: 1,
                last_arabic: false,
                anchor: None,
                history: Vec::new(),
                reopened: None,
                erased: None,
                pending_check: None,
                joiner_end: None,
                composition: None,
                context: None,
                comp_ctx: None,
                eaten: [false; 256],
                popup: None,
                text_rect: RECT::default(),
                rect_known: false,
                owner_hwnd: HWND::default(),
                edit_sink: None,
                layout_sink: TF_INVALID_COOKIE,
                scope: (0, ScopeClass::Normal),
                scope_stamp: (0, 0, 0, 0),
            }),
            pending: Rc::new(Cell::new(0)),
            terminated: Cell::new(false),
            cleaned_up: Cell::new(false),
            in_edit: Rc::new(Cell::new(false)),
            relayout_queued: Rc::new(Cell::new(false)),
            layout_settled: Cell::new(false),
            relayout_budget: Cell::new(0),
        })
    }
}

impl Drop for TextService {
    fn drop(&mut self) {
        release_object();
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(
        &self,
        ptim: windows_core::Ref<'_, ITfThreadMgr>,
        tid: u32,
    ) -> windows::core::Result<()> {
        ITfTextInputProcessorEx_Impl::ActivateEx(self, ptim, tid, 0)
    }

    fn Deactivate(&self) -> windows::core::Result<()> {
        // Not `guard`: unadvising sinks and destroying the popup must happen in passthrough too.
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.finalize_composition();
            let (tm, tid, c_mgr, c_focus, key_sink, popup) = {
                let Ok(mut s) = self.state.try_borrow_mut() else {
                    return Ok(());
                };
                s.anchor = None;
                s.history.clear();
                s.list = CandidateList::default();
                let layout = std::mem::replace(&mut s.layout_sink, TF_INVALID_COOKIE);
                if let Some((ctx, cookie)) = s.edit_sink.take() {
                    // SAFETY: plain COM calls on the context we advised.
                    unsafe {
                        if let Ok(src) = ctx.cast::<ITfSource>() {
                            let _ = src.UnadviseSink(cookie);
                            if layout != TF_INVALID_COOKIE {
                                let _ = src.UnadviseSink(layout);
                            }
                        }
                    }
                }
                let out = (
                    s.thread_mgr.take(),
                    s.client_id,
                    s.cookie_thread_mgr,
                    s.cookie_thread_focus,
                    s.key_sink,
                    s.popup.take(),
                );
                s.cookie_thread_mgr = TF_INVALID_COOKIE;
                s.cookie_thread_focus = TF_INVALID_COOKIE;
                s.key_sink = false;
                out
            };
            drop(popup);
            if let Some(tm) = tm {
                // SAFETY: plain COM calls on the thread manager we were activated with.
                unsafe {
                    if let Ok(source) = tm.cast::<ITfSource>() {
                        for cookie in [c_mgr, c_focus] {
                            if cookie != TF_INVALID_COOKIE {
                                let _ = source.UnadviseSink(cookie);
                            }
                        }
                    }
                    if key_sink {
                        if let Ok(km) = tm.cast::<ITfKeystrokeMgr>() {
                            let _ = km.UnadviseKeyEventSink(tid);
                        }
                    }
                }
            }
            let _ = with_kanmli(|kn| kn.flush_store(Duration::from_millis(200)));
            Ok(())
        }));
        r.unwrap_or(Ok(()))
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(
        &self,
        ptim: windows_core::Ref<'_, ITfThreadMgr>,
        tid: u32,
        dwflags: u32,
    ) -> windows::core::Result<()> {
        guard(Ok(()), || {
            let tm = ptim.ok()?.clone();
            let settings = {
                let Ok(mut s) = self.state.try_borrow_mut() else {
                    return Err(E_FAIL.into());
                };
                s.thread_mgr = Some(tm.clone());
                s.client_id = tid;
                s.secure_mode = (dwflags & TF_TMAE_SECUREMODE) != 0;
                s.settings_allowed = !s.secure_mode && !kanmli_paths::is_app_container();
                reload_settings(&mut s);
                s.settings.clone()
            };
            if !init_kanmli(&settings) {
                return Ok(());
            }
            let mut cookies = (TF_INVALID_COOKIE, TF_INVALID_COOKIE);
            let mut key_sink = false;
            let mut atom = 0i32;
            // SAFETY: plain COM calls; no state borrow is held.
            unsafe {
                if let Ok(source) = tm.cast::<ITfSource>() {
                    let unk: windows::core::IUnknown = self.to_interface();
                    if let Ok(c) = source.AdviseSink(&ITfThreadMgrEventSink::IID, &unk) {
                        cookies.0 = c;
                    }
                    if let Ok(c) = source.AdviseSink(&ITfThreadFocusSink::IID, &unk) {
                        cookies.1 = c;
                    }
                }
                if let Ok(km) = tm.cast::<ITfKeystrokeMgr>() {
                    let sink: ITfKeyEventSink = self.to_interface();
                    key_sink = km.AdviseKeyEventSink(tid, &sink, true).is_ok();
                }
                if let Ok(cat) = CoCreateInstance::<_, ITfCategoryMgr>(
                    &CLSID_TF_CategoryMgr,
                    None,
                    CLSCTX_INPROC_SERVER,
                ) {
                    atom = cat.RegisterGUID(&GUID_ATTR_INPUT).unwrap_or(0) as i32;
                }
            }
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.cookie_thread_mgr = cookies.0;
                s.cookie_thread_focus = cookies.1;
                s.key_sink = key_sink;
                s.attr_input = atom;
            }
            Ok(())
        })
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(
        &self,
        _: windows_core::Ref<'_, ITfDocumentMgr>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnUninitDocumentMgr(
        &self,
        _: windows_core::Ref<'_, ITfDocumentMgr>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnSetFocus(
        &self,
        _focus: windows_core::Ref<'_, ITfDocumentMgr>,
        _prev: windows_core::Ref<'_, ITfDocumentMgr>,
    ) -> windows::core::Result<()> {
        let r = guard(Ok(()), || {
            self.finalize_composition();
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.anchor = None;
                s.rect_known = false;
                s.history.clear();
                s.eaten = [false; 256];
            }
            Ok(())
        });
        self.passthrough_cleanup();
        r
    }
    fn OnPushContext(&self, _: windows_core::Ref<'_, ITfContext>) -> windows::core::Result<()> {
        Ok(())
    }
    fn OnPopContext(&self, _: windows_core::Ref<'_, ITfContext>) -> windows::core::Result<()> {
        Ok(())
    }
}

impl ITfThreadFocusSink_Impl for TextService_Impl {
    fn OnSetThreadFocus(&self) -> windows::core::Result<()> {
        let r = guard(Ok(()), || {
            let _ = self.state.try_borrow_mut().is_ok_and(|mut s| {
                if !s.composing() {
                    reload_settings(&mut s)
                } else {
                    false
                }
            });
            self.show_popup();
            Ok(())
        });
        self.passthrough_cleanup();
        r
    }
    fn OnKillThreadFocus(&self) -> windows::core::Result<()> {
        let r = guard(Ok(()), || {
            self.hide_popup();
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.eaten = [false; 256];
            }
            Ok(())
        });
        self.passthrough_cleanup();
        r
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _: BOOL) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        let r = guard(Ok(BOOL::from(false)), || {
            let (decision, key) = self.decide(pic.as_ref(), wparam, lparam);
            if !decision.eat && key != Key::Modifier {
                self.drop_anchor();
            }
            Ok(BOOL::from(decision.eat))
        });
        self.passthrough_cleanup();
        r
    }

    fn OnKeyDown(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        let r = guard(Ok(BOOL::from(false)), || {
            let (decision, key) = self.decide(pic.as_ref(), wparam, lparam);
            if decision.action != Action::ReEdit && key != Key::Modifier {
                self.drop_anchor();
            }
            let Some(ctx) = pic.as_ref() else {
                return Ok(BOOL::from(false));
            };
            if !decision.eat {
                if key == Key::Backspace {
                    self.note_host_edit(ctx);
                }
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    s.eaten[wparam.0 & 0xFF] = false;
                }
                return Ok(BOOL::from(false));
            }
            self.settle_pending(ctx);
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.context = Some(ctx.clone());
            }
            let eaten = self.execute(ctx, decision.action);
            if eaten {
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    s.eaten[wparam.0 & 0xFF] = true;
                }
            }
            Ok(BOOL::from(eaten))
        });
        self.passthrough_cleanup();
        r
    }

    fn OnTestKeyUp(
        &self,
        _pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(Ok(BOOL::from(false)), || {
            let eaten = self
                .state
                .try_borrow()
                .map(|s| s.eaten[wparam.0 & 0xFF])
                .unwrap_or(false);
            Ok(BOOL::from(eaten))
        })
    }

    fn OnKeyUp(
        &self,
        _pic: windows_core::Ref<'_, ITfContext>,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> windows::core::Result<BOOL> {
        guard(Ok(BOOL::from(false)), || {
            let eaten = match self.state.try_borrow_mut() {
                Ok(mut s) => std::mem::replace(&mut s.eaten[wparam.0 & 0xFF], false),
                Err(_) => false,
            };
            Ok(BOOL::from(eaten))
        })
    }

    fn OnPreservedKey(
        &self,
        _pic: windows_core::Ref<'_, ITfContext>,
        rguid: *const GUID,
    ) -> windows::core::Result<BOOL> {
        guard(Ok(BOOL::from(false)), || {
            // SAFETY: TSF passes a valid GUID pointer; checked for null.
            if rguid.is_null() || unsafe { *rguid } != GUID::from_u128(GUID_PRESERVED_SWITCH) {
                return Ok(BOOL::from(false));
            }
            self.switch_dialect();
            Ok(BOOL::from(true))
        })
    }
}

impl ITfTextEditSink_Impl for TextService_Impl {
    fn OnEndEdit(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        ecreadonly: u32,
        peditrecord: windows_core::Ref<'_, ITfEditRecord>,
    ) -> windows::core::Result<()> {
        let r = guard(Ok(()), || {
            let Some(ctx) = pic.as_ref() else {
                return Ok(());
            };
            let comp = match self.state.try_borrow() {
                Ok(s) if s.composing() => s.composition.clone(),
                _ => return Ok(()),
            };
            let Some(comp) = comp else {
                return Ok(());
            };
            // SAFETY: COM calls inside the read-only edit cookie TSF passed to this callback.
            let outside = unsafe {
                let changed = peditrecord
                    .as_ref()
                    .and_then(|r| r.GetSelectionStatus().ok())
                    .is_none_or(|b| b.as_bool());
                changed && selection_outside(ctx, ecreadonly, &comp)
            };
            if outside {
                self.finalize_composition();
            }
            Ok(())
        });
        self.passthrough_cleanup();
        r
    }
}

impl ITfTextLayoutSink_Impl for TextService_Impl {
    fn OnLayoutChange(
        &self,
        pic: windows_core::Ref<'_, ITfContext>,
        _lcode: TfLayoutCode,
        _pview: windows_core::Ref<'_, ITfContextView>,
    ) -> windows::core::Result<()> {
        let r = guard(Ok(()), || {
            let Some(ctx) = pic.as_ref() else {
                return Ok(());
            };
            if self.in_edit.get()
                || self.relayout_queued.get()
                || self.layout_settled.get()
                || self.relayout_budget.get() == 0
            {
                return Ok(());
            }
            let ours = match self.state.try_borrow() {
                Ok(s) => {
                    s.composing()
                        && s.popup.as_ref().is_some_and(|p| p.is_visible())
                        && s.comp_ctx.as_ref().is_some_and(|c| same_object(c, ctx))
                }
                Err(_) => false,
            };
            if ours {
                self.relayout_budget.set(self.relayout_budget.get() - 1);
                self.relayout_queued.set(true);
                self.run(ctx, DocOp::Relayout);
            }
            Ok(())
        });
        self.passthrough_cleanup();
        r
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    fn OnCompositionTerminated(
        &self,
        ecwrite: u32,
        pcomposition: windows_core::Ref<'_, ITfComposition>,
    ) -> windows::core::Result<()> {
        guard(Ok(()), || {
            let ctx_attr = pcomposition.as_ref().and_then(|c| {
                // SAFETY: COM calls on the composition being terminated, inside its edit cookie.
                unsafe {
                    let range = c.GetRange().ok()?;
                    let ctx = range.GetContext().ok()?;
                    Some((ctx, range))
                }
            });
            if let Some((ctx, range)) = ctx_attr {
                // SAFETY: `ecwrite` is the write cookie TSF granted for this callback.
                unsafe { clear_attr(&ctx, ecwrite, &range) };
            }
            match self.state.try_borrow_mut() {
                Ok(mut s) => {
                    s.composition = None;
                    s.comp_ctx = None;
                    s.list = CandidateList::default();
                    s.selected = 0;
                    s.expanded = false;
                }
                Err(_) => self.terminated.set(true),
            }
            self.hide_popup();
            Ok(())
        })
    }
}

impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> windows::core::Result<IEnumTfDisplayAttributeInfo> {
        guard(
            Err(E_FAIL.into()),
            || Ok(EnumDisplayAttributeInfo::create()),
        )
    }
    fn GetDisplayAttributeInfo(
        &self,
        guid: *const GUID,
    ) -> windows::core::Result<ITfDisplayAttributeInfo> {
        guard(Err(E_FAIL.into()), || {
            if guid.is_null() {
                return Err(E_INVALIDARG.into());
            }
            // SAFETY: checked non-null.
            DisplayAttributeInfo::lookup(unsafe { &*guid }).ok_or_else(|| E_INVALIDARG.into())
        })
    }
}

impl ITfFunction_Impl for TextService_Impl {
    fn GetDisplayName(&self) -> windows::core::Result<windows::core::BSTR> {
        guard(Err(E_FAIL.into()), || {
            Ok(windows::core::BSTR::from("Kanmli"))
        })
    }
}

impl ITfFnConfigure_Impl for TextService_Impl {
    fn Show(
        &self,
        _hwndparent: HWND,
        _langid: u16,
        _rguidprofile: *const GUID,
    ) -> windows::core::Result<()> {
        guard(Err(E_FAIL.into()), || {
            // Keyboard options in Windows Settings open the layout test window.
            let secure = self
                .state
                .try_borrow()
                .map(|s| s.secure_mode)
                .unwrap_or(true);
            if secure || kanmli_paths::is_app_container() || !self.spawn_layout_test() {
                return Err(E_FAIL.into());
            }
            Ok(())
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Menu, Latin switch and the layout test window

impl TextService_Impl {
    /// Show the Kanmli menu (the candidate window's gear tab). Mouse path, never the key path.
    fn show_kanmli_menu(&self) {
        let Ok((settings, allowed)) = self
            .state
            .try_borrow()
            .map(|s| (s.settings.clone(), s.settings_allowed))
        else {
            return;
        };
        let (score, base) = with_kanmli(|kn| (settings.score_line(kn), Settings::base_line(kn)))
            .unwrap_or_default();
        let items = traymenu::build(&settings, &score, &base, allowed, &follow_hint());
        let Some(cmd) = menu::show_menu(&items, menu::arabic_ui()) else {
            return;
        };
        self.menu_command(cmd);
    }

    fn menu_command(&self, cmd: u32) {
        if cmd == traymenu::CMD_WINDOWS_LATIN {
            self.windows_latin();
            return;
        }
        if cmd == traymenu::CMD_ABOUT {
            self.show_about();
            return;
        }
        if !self.state.try_borrow().is_ok_and(|s| s.settings_allowed) {
            return;
        }
        self.finalize_composition();
        // Mouse path: update settings, apply to the engine, save atomically.
        let effect = match self.state.try_borrow_mut() {
            Ok(mut s) => {
                let effect = traymenu::apply(cmd, &mut s.settings);
                if effect == Effect::Settings {
                    save_settings(&mut s);
                }
                effect
            }
            Err(_) => return,
        };
        match effect {
            Effect::Settings => {}
            Effect::LayoutTest => {
                if !self.spawn_layout_test() {
                    kanmli_paths::log_error("menu: could not start the layout test");
                }
            }
            Effect::Forget => {
                // SAFETY: plain MessageBoxW with static strings.
                let answer = unsafe {
                    MessageBoxW(
                        None,
                        windows::core::w!("Forget everything Kanmli learned? Your corrections and preferred words are deleted. The base and the default word list stay."),
                        windows::core::w!("Forget everything I learned?"),
                        MB_OKCANCEL,
                    )
                };
                if answer == IDOK {
                    if let Some(ok) = with_kanmli(|kn| {
                        kn.forget_all();
                        kn.flush_store(Duration::from_millis(500))
                    }) {
                        if !ok {
                            kanmli_paths::log_error("forget: learning store did not flush in time");
                        }
                    }
                }
            }
            Effect::Recent => {
                let items: Vec<LearnedItem> =
                    with_kanmli(|kn| kn.learned_recent(20)).unwrap_or_default();
                let text = if items.is_empty() {
                    "Nothing learned yet. Words you pick from the list or correct afterwards appear here.".to_string()
                } else {
                    let mut out = String::from("Typing the Latin on the left now gives the Arabic word on the right first.\n\n");
                    for it in &items {
                        out.push_str(&format!(
                            "{}  →  {}\n",
                            it.latin,
                            if it.raw { "(keep the Latin)" } else { &it.word }
                        ));
                    }
                    out
                };
                let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
                // SAFETY: NUL-terminated UTF-16 string of the message box.
                unsafe {
                    let _ = MessageBoxW(
                        None,
                        windows::core::PCWSTR(wide.as_ptr()),
                        windows::core::w!("Recently learned"),
                        windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(0x40),
                    );
                }
            }
            _ => {}
        }
    }

    fn show_about(&self) {
        let (dialect, letters, words) = {
            let s = self.state.try_borrow().ok();
            let letters = s.as_ref().map(|s| s.settings.letters);
            let dialect = s.as_ref().map(|s| s.settings.dialect.badge());
            let words = with_kanmli(|kn| kn.default_words());
            (dialect, letters, words)
        };
        let letters_label = match letters {
            Some(Letters::French) => "French (AZERTY)".to_string(),
            Some(Letters::Us) => "US (QWERTY)".to_string(),
            _ => format!("Follow my Windows keyboard ({})", follow_hint()),
        };
        let text = format!(
            "Kanmli {}\n\nType Arabic in Latin letters (Arabizi), offline. Darija first.\n\
             Space: insert the highlighted word · Enter: without a space · ↑↓/Tab/Alt+1–9: choose · \
             Esc: keep the Latin · Shift+Space: Latin and a space · Ctrl+Shift+D: switch dialect.\n\
             The Kanmli menu (gear tab in the candidate list) has the dialect, letters layout, \
             learning and layout test.\n\n\
             Dialect: {}\nLetters: {}\nDefault word list: {} words, {} names.\n\n\
             Engine: Type3arabi 1.1.5 (Apache-2.0). Language model: CC BY-NC-SA 4.0, non-commercial use only.",
            env!("CARGO_PKG_VERSION"),
            dialect.unwrap_or_else(|| "Darija · دارجة".into()),
            letters_label,
            words.map(|w| w.words).unwrap_or(0),
            words.map(|w| w.names).unwrap_or(0),
        );
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: NUL-terminated UTF-16 string of the message box.
        unsafe {
            let _ = MessageBoxW(
                None,
                windows::core::PCWSTR(wide.as_ptr()),
                windows::core::w!("About Kanmli"),
                windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(0x40),
            );
        }
    }

    /// Hand this app over to Windows' own Latin keyboard (English first, else the first non-Arabic
    /// layout), the same request Windows' own switcher posts.
    fn windows_latin(&self) {
        self.finalize_composition();
        let mut list = [HKL::default(); 64];
        // SAFETY: the slice is a valid writable buffer.
        let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) } as usize;
        let loaded: Vec<usize> = list[..n.min(list.len())]
            .iter()
            .map(|h| h.0 as usize)
            .collect();
        let Some(hkl) = crate::traymenu::latin_layout(&loaded) else {
            return;
        };
        // SAFETY: GetFocus is this (the app's) thread's focus window.
        let target = unsafe {
            let focus = GetFocus();
            if focus.is_invalid() {
                GetForegroundWindow()
            } else {
                GetAncestor(focus, GA_ROOT)
            }
        };
        if !target.is_invalid() {
            // SAFETY: posting a standard message to a top-level window (no setting changes).
            unsafe {
                let _ = PostMessageW(
                    Some(target),
                    WM_INPUTLANGCHANGEREQUEST,
                    WPARAM(0),
                    LPARAM(hkl as isize),
                );
            }
        }
    }

    /// Start the layout test window (`kanmli-hotkey.exe --layout-test`, installed next to the
    /// `x64`/`x86` folders). CreateProcessW, not ShellExecuteW: this can run on a host's UI thread.
    fn spawn_layout_test(&self) -> bool {
        let Some(dll) = dll::dll_path() else {
            return false;
        };
        let Some(exe) = dll
            .ancestors()
            .skip(1)
            .take(2)
            .map(|d| d.join("kanmli-hotkey.exe"))
            .find(|p| p.is_file())
        else {
            return false;
        };
        // SAFETY: NUL-terminated buffers that outlive the call; `cmd` is writable as
        // CreateProcessW requires; the returned handles are closed right away.
        unsafe {
            use windows::Win32::System::Threading::{
                CreateProcessW, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
            };
            let app: Vec<u16> = exe
                .as_os_str()
                .to_string_lossy()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let mut cmd: Vec<u16> = format!("\"{}\" --layout-test", exe.display())
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let dir: Vec<u16> = exe
                .parent()
                .map(|d| d.as_os_str().to_string_lossy().into_owned())
                .unwrap_or_default()
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let si = STARTUPINFOW {
                cb: std::mem::size_of::<STARTUPINFOW>() as u32,
                ..Default::default()
            };
            let mut pi = PROCESS_INFORMATION::default();
            let ok = CreateProcessW(
                windows::core::PCWSTR(app.as_ptr()),
                Some(windows::core::PWSTR(cmd.as_mut_ptr())),
                None,
                None,
                false,
                PROCESS_CREATION_FLAGS(0),
                None,
                windows::core::PCWSTR(dir.as_ptr()),
                &si,
                &mut pi,
            )
            .is_ok();
            if ok {
                let _ = windows::Win32::Foundation::CloseHandle(pi.hThread);
                let _ = windows::Win32::Foundation::CloseHandle(pi.hProcess);
            }
            ok
        }
    }
}

// ---------------------------------------------------------------------------------------------

impl TextService_Impl {
    fn drop_anchor(&self) {
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.anchor = None;
        }
    }

    fn drop_dead_state(&self, ctx: Option<&ITfContext>) {
        if self.terminated.take() {
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.composition = None;
                s.comp_ctx = None;
                s.list = CandidateList::default();
                s.selected = 0;
                s.expanded = false;
            }
            self.hide_popup();
            diag("composition ended by the app while busy; state reset");
        }
        let elsewhere = match (ctx, self.state.try_borrow()) {
            (Some(ctx), Ok(s)) => {
                s.composing() && s.comp_ctx.as_ref().is_some_and(|c| !same_object(c, ctx))
            }
            _ => false,
        };
        if elsewhere {
            self.finalize_composition();
            diag("key from another context; composition finalized");
        }
    }

    fn passthrough_cleanup(&self) {
        if !is_disabled() || self.cleaned_up.replace(true) {
            return;
        }
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let popup = self
                .state
                .try_borrow_mut()
                .ok()
                .and_then(|mut s| s.popup.take());
            if let Some(mut p) = popup {
                p.hide();
            }
            self.finalize_composition();
        }));
    }

    fn decide(&self, ctx: Option<&ITfContext>, wparam: WPARAM, lparam: LPARAM) -> (Decision, Key) {
        // SAFETY: GetMessageExtraInfo has no preconditions.
        if unsafe { GetMessageExtraInfo() }.0 as usize == REINJECT_MAGIC {
            return (PASS, Key::Other);
        }
        self.drop_dead_state(ctx);
        let Ok((composing, tid, settings)) = self.state.try_borrow_mut().map(|mut s| {
            // At word start pick up a settings change (the layout test window or another app
            // may have written it), before this key is translated.
            if !s.composing() {
                reload_settings(&mut s);
            }
            (s.composing(), s.client_id, s.settings.clone())
        }) else {
            return (PASS, Key::Other);
        };
        let mut mode = evaluate_context_mode(ctx);
        let raw = self
            .state
            .try_borrow()
            .map(|s| s.list.raw.clone())
            .unwrap_or_default();
        let (key, mods) = translate_key(wparam, lparam, settings.letters, settings.digit_row, &raw);
        // Input scopes (R9): read at word start, kept for the word.
        if let Some(c) = ctx.filter(|_| mode != ContextMode::Off) {
            let id = c.as_raw() as usize;
            // SAFETY: GetMessageTime has no preconditions.
            let stamp = (id, wparam.0, lparam.0, unsafe { GetMessageTime() });
            let fresh = self
                .state
                .try_borrow()
                .is_ok_and(|s| s.scope_stamp != stamp);
            if fresh && !composing && matches!(key, Key::Char(_) | Key::NumpadDigit(_)) {
                let class = input_scopes(c, tid)
                    .map(|v| classify_scopes(&v))
                    .unwrap_or(ScopeClass::Normal);
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    s.scope = (id, class);
                    s.scope_stamp = stamp;
                }
            }
            let class = self
                .state
                .try_borrow()
                .map(|s| {
                    if s.scope.0 == id {
                        s.scope.1
                    } else {
                        ScopeClass::Normal
                    }
                })
                .unwrap_or(ScopeClass::Normal);
            if class == ScopeClass::Latin && mode != ContextMode::Off {
                mode = ContextMode::Latin;
            }
            // Learning is off on the secure desktop and in Latin/private scopes.
            let learns = !self.state.try_borrow().is_ok_and(|s| s.secure_mode)
                && class == ScopeClass::Normal;
            with_kanmli(|kn| kn.set_learning_enabled(settings.learning && learns));
        }
        let Ok(s) = self.state.try_borrow() else {
            return (PASS, key);
        };
        let rs = crate::keyrouter::RouterState {
            context: mode,
            composing: s.composing(),
            last_arabic: s.last_arabic,
            reedit_anchor: s.anchor.is_some(),
        };
        (classify(&rs, key, mods), key)
    }

    fn switch_dialect(&self) {
        let composing = self.state.try_borrow().is_ok_and(|s| s.composing());
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.settings.switch_to_previous();
            with_kanmli(|kn| kn.choose_dialect(s.settings.dialect.0));
            if composing {
                if let Some(list) = with_kanmli(|kn| kn.list()) {
                    s.list = list;
                    s.selected = 0;
                    s.expanded = false;
                    s.navigated = false;
                }
            }
            s.settings_mtime = s.settings.save();
        }
        if composing {
            self.show_popup();
        }
    }

    fn execute(&self, ctx: &ITfContext, action: Action) -> bool {
        match action {
            Action::Pass => false,
            Action::AppendChar(c) => {
                self.push_char(ctx, c, false);
                true
            }
            Action::AppendNumpadDigit(d) => {
                self.push_char(ctx, d, true);
                true
            }
            Action::InsertLatin(c) => {
                self.run(
                    ctx,
                    DocOp::Insert {
                        text: utf16(&c.to_string()),
                        check: false,
                    },
                );
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    s.last_arabic = false;
                }
                true
            }
            Action::InsertPunctuation(c) => {
                let arabic = self.state.try_borrow().is_ok_and(|s| s.last_arabic);
                let out = if arabic {
                    Kanmli::arabic_punctuation(c)
                } else {
                    c
                };
                self.run(
                    ctx,
                    DocOp::Insert {
                        text: utf16(&out.to_string()),
                        check: false,
                    },
                );
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    s.last_arabic = is_arabic_word(&out.to_string());
                }
                true
            }
            Action::Backspace => {
                let op = {
                    let Ok(mut s) = self.state.try_borrow_mut() else {
                        return false;
                    };
                    s.list = with_kanmli(|kn| kn.pop_char()).unwrap_or_default();
                    s.selected = 0;
                    s.expanded = false;
                    s.navigated = false;
                    if s.list.is_empty() {
                        None
                    } else {
                        if s.letter_mode {
                            self.refresh_letter_mode(&mut s);
                        }
                        Some(s.preview_op())
                    }
                };
                match op {
                    Some(op) => self.run(ctx, op),
                    None => {
                        self.hide_popup();
                        self.run(
                            ctx,
                            DocOp::Commit {
                                text: Vec::new(),
                                suffix: Vec::new(),
                                meta: None,
                            },
                        );
                    }
                }
                true
            }
            Action::ReEdit => self.reedit(ctx),
            Action::Move(delta) => {
                let op = {
                    let Ok(mut s) = self.state.try_borrow_mut() else {
                        return false;
                    };
                    let total = s.choice_count();
                    if total == 0 {
                        return true;
                    }
                    s.navigated = true;
                    if !s.expanded
                        && (delta.unsigned_abs() as usize > 1
                            || s.selected as isize + delta as isize >= COLLAPSED_COUNT as isize)
                    {
                        s.expanded = true;
                    }
                    let d = delta as isize;
                    s.selected = if d.abs() == 1 {
                        ((s.selected as isize + d).rem_euclid(total as isize)) as usize
                    } else {
                        (s.selected as isize + d).clamp(0, total as isize - 1) as usize
                    };
                    if s.selected >= COLLAPSED_COUNT {
                        s.expanded = true;
                    }
                    s.preview_op()
                };
                self.run(ctx, op);
                true
            }
            Action::Pick(n) => {
                if let Ok(mut s) = self.state.try_borrow_mut() {
                    let total = s.choice_count();
                    if total == 0 {
                        return true;
                    }
                    s.selected = n.min(total - 1);
                    s.navigated = true;
                }
                self.commit(ctx, KANMLI_PICK, None);
                true
            }
            Action::CommitSpace => {
                let how = self.state.try_borrow().is_ok_and(|s| s.navigated);
                self.commit(ctx, if how { KANMLI_PICK } else { KANMLI_SPACE }, None);
                true
            }
            Action::CommitNoSpace => {
                self.commit(ctx, KANMLI_ENTER, None);
                true
            }
            Action::CommitRaw | Action::CommitRawSpace => {
                let how = if action == Action::CommitRawSpace {
                    KANMLI_RAW_SPACE
                } else {
                    KANMLI_RAW
                };
                self.commit(ctx, how, None);
                true
            }
            Action::CommitThenPunctuation(c) => {
                self.commit(ctx, KANMLI_PUNCT, Some(c));
                true
            }
            Action::CommitAndReinject => {
                self.commit(ctx, KANMLI_ENTER, None);
                false
            }
            Action::SwitchDialect => {
                self.switch_dialect();
                true
            }
        }
    }

    /// Read one character on either side of the caret to detect "typing inside an Arabic word"
    /// (Composer.swift `touchingArabic`). Runs inside a short read-only edit session.
    fn touching_arabic(&self, ctx: &ITfContext) -> Option<u32> {
        let ctx2 = ctx.clone();
        let found = Rc::new(Cell::new(None));
        let found2 = found.clone();
        let session: ITfEditSession = EditSession::new(move |ec| {
            // SAFETY: COM calls inside the read-only edit cookie TSF granted.
            unsafe {
                let Some(sel) = selection_range(&ctx2, ec) else {
                    return Ok(());
                };
                let before = read_char_before(&sel, ec);
                let after = read_char_after(&sel, ec);
                found2.set(match (before, after) {
                    (false, true) => Some(0),
                    (true, true) => Some(1),
                    (true, false) => Some(2),
                    (false, false) => None,
                });
            }
            Ok(())
        })
        .into();
        // SAFETY: read-only edit session on a live context; no state borrow held.
        let _ = unsafe {
            ctx.RequestEditSession(
                self.state.try_borrow().map(|s| s.client_id).unwrap_or(0),
                &session,
                TF_ES_SYNC,
            )
        };
        found.get()
    }

    fn push_char(&self, ctx: &ITfContext, c: char, numpad: bool) {
        // At word start, detect letter-mode (1-2 Latin chars touching an Arabic word).
        // (Settings are reloaded in `decide`, before the key is translated.)
        let mut letter_mode = false;
        let mut letter_pos = 1;
        let was_empty = self.state.try_borrow().is_ok_and(|s| s.list.is_empty());
        if was_empty && (t3a_engine::normalize::is_token_char(c) || c.is_ascii_digit()) {
            let touching = self.touching_arabic(ctx);
            let joiner = self
                .state
                .try_borrow()
                .is_ok_and(|s| s.joiner_end.is_some());
            if !joiner {
                letter_mode = touching.is_some();
                letter_pos = touching.unwrap_or(1);
            }
        }
        let op = {
            let Ok(mut s) = self.state.try_borrow_mut() else {
                return;
            };
            let input = if numpad {
                t3a_engine::normalize::InputChar::numpad(c)
            } else {
                t3a_engine::normalize::InputChar::new(c)
            };
            match with_kanmli(|kn| kn.push_input(input)) {
                Some(list) if !list.is_empty() => {
                    if was_empty {
                        s.letter_mode = letter_mode;
                        s.letter_pos = letter_pos;
                        s.navigated = false;
                    }
                    s.list = list;
                    s.selected = 0;
                    s.expanded = false;
                    if s.letter_mode {
                        if s.list.raw.chars().count() > 2 {
                            s.letter_mode = false;
                            s.list = with_kanmli(|kn| kn.list()).unwrap_or_default();
                        } else {
                            self.refresh_letter_mode(&mut s);
                        }
                    }
                    Some(s.preview_op())
                }
                _ => None,
            }
        };
        if let Some(op) = op {
            self.run(ctx, op);
        }
    }

    fn refresh_letter_mode(&self, s: &mut State) {
        if let Some(letters) = with_kanmli(|kn| kn.letters_for(&s.list.raw, s.letter_pos)) {
            s.list.items = letters.items;
            let raw = s.list.raw.clone();
            s.list.items.push(kanmli_core::api::Candidate {
                text: raw,
                kind: "RawLatin".into(),
            });
            s.selected = 0;
        }
    }

    /// Commit the highlighted candidate (or the letter in letter mode), then `suffix`.
    fn commit(&self, ctx: &ITfContext, how: u32, punct: Option<char>) {
        let op = {
            let Ok(mut s) = self.state.try_borrow_mut() else {
                return;
            };
            if !s.composing() {
                return;
            }
            if s.letter_mode {
                let raw = s.list.raw.clone();
                let text = match how {
                    KANMLI_RAW => raw.clone(),
                    KANMLI_RAW_SPACE => format!("{raw} "),
                    _ => s
                        .list
                        .items
                        .get(s.selected.min(s.list.choice_count().saturating_sub(1)))
                        .map(|c| c.text.clone())
                        .unwrap_or_else(|| {
                            s.list.items.first().map(|c| c.text.clone()).unwrap_or(raw)
                        }),
                };
                with_kanmli(|kn| kn.reset_session());
                s.list = CandidateList::default();
                s.selected = 0;
                s.expanded = false;
                s.navigated = false;
                s.letter_mode = false;
                s.anchor = None;
                DocOp::Insert {
                    text: utf16(&text),
                    check: true,
                } // letter edit may correct a word
            } else {
                let before = s.last_arabic;
                let r: CommitInfo =
                    with_kanmli(|kn| kn.commit_at(s.selected, how)).unwrap_or_default();
                let mut suffix = String::new();
                if r.space {
                    suffix.push(' ');
                }
                if let Some(c) = punct {
                    let arabic = r.arabic || (r.kind == "Number" && before);
                    let out = if arabic {
                        Kanmli::arabic_punctuation(c)
                    } else {
                        c
                    };
                    suffix.push(out);
                }
                s.anchor = punct.is_none().then(|| ReEditAnchor {
                    key: r.key.clone(),
                    latin: r.latin.clone(),
                    word: r.t.clone(),
                    trailing_space: r.space,
                    rank: r.rank,
                });
                s.last_arabic = r.arabic || (r.kind == "Number" && before);
                s.list = CandidateList::default();
                s.selected = 0;
                s.expanded = false;
                s.navigated = false;
                s.letter_mode = false;
                let meta = (r.arabic && !r.key.is_empty()).then(|| CommitMeta {
                    key: r.key.clone(),
                    word: r.t.clone(),
                    arabic: r.arabic,
                });
                DocOp::Commit {
                    text: utf16(&r.t),
                    suffix: utf16(&suffix),
                    meta,
                }
            }
        };
        self.hide_popup();
        self.run(ctx, op);
    }

    fn reedit(&self, ctx: &ITfContext) -> bool {
        let op = {
            let Ok(mut s) = self.state.try_borrow_mut() else {
                return false;
            };
            let Some(anchor) = s.anchor.take() else {
                return false;
            };
            if anchor.trailing_space {
                s.anchor = Some(ReEditAnchor {
                    trailing_space: false,
                    ..anchor
                });
                return false;
            }
            let list = with_kanmli(|kn| {
                kn.cancel_weak_vote(&anchor.key, &anchor.word);
                kn.reopen_latin(&anchor.latin, anchor.rank)
            });
            let Some(list) = list.filter(|l| !l.is_empty()) else {
                return false;
            };
            let total = list.choice_count();
            s.selected = anchor.rank.min(total.saturating_sub(1));
            s.expanded = s.selected >= COLLAPSED_COUNT;
            s.navigated = false;
            s.letter_mode = false;
            s.list = list;
            s.reopened = Some(Recent {
                key: anchor.key,
                original: anchor.word.clone(),
                word: anchor.word.clone(),
                start: 0,
                time: Instant::now(),
                edited_at: None,
            });
            DocOp::ReEdit {
                expect: utf16(&anchor.word),
            }
        };
        self.run(ctx, op);
        true
    }

    /// End the current composition keeping its text (focus change / deactivation).
    fn finalize_composition(&self) {
        let comp = match self.state.try_borrow_mut() {
            Ok(mut s) => {
                s.list = CandidateList::default();
                s.selected = 0;
                s.expanded = false;
                s.comp_ctx = None;
                s.composition.clone()
            }
            Err(_) => None,
        };
        self.hide_popup();
        let ctx = comp.and_then(|c| {
            // SAFETY: COM queries on our own live composition.
            unsafe { c.GetRange().and_then(|r| r.GetContext()).ok() }
        });
        if let Some(ctx) = ctx {
            self.run(&ctx, DocOp::Finalize);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Popup

    fn hide_popup(&self) {
        let popup = self
            .state
            .try_borrow_mut()
            .ok()
            .and_then(|mut s| s.popup.take());
        if let Some(mut p) = popup {
            p.hide();
            if let Ok(mut s) = self.state.try_borrow_mut() {
                s.popup = Some(p);
            }
        }
    }

    fn show_popup(&self) {
        let (model, rect, popup, owner, theme) = {
            let Ok(mut s) = self.state.try_borrow_mut() else {
                return;
            };
            if !s.composing() {
                return;
            }
            let theme = match s.settings.theme {
                Theme::Dark => UiTheme::DARK,
                Theme::Light => UiTheme::LIGHT,
            };
            let model = s.popup_model();
            let owner = s.owner_hwnd;
            let popup = s
                .popup
                .take()
                .filter(|p| p.owner() == owner && p.is_alive());
            (model, s.text_rect, popup, owner, theme)
        };
        let Some(mut popup) = popup.or_else(|| {
            let mut p = PopupWindow::new_owned(owner).ok()?;
            let this = self.to_object();
            p.set_handler(std::rc::Rc::new(move |ev| {
                guard((), || this.on_popup_event(ev));
                this.passthrough_cleanup();
            }));
            Some(p)
        }) else {
            return;
        };
        popup.set_theme(theme);
        popup.show(model, (rect.left, rect.top, rect.right, rect.bottom));
        if let Ok(mut s) = self.state.try_borrow_mut() {
            s.popup = Some(popup);
        }
    }

    fn on_popup_event(&self, ev: PopupEvent) {
        if ev == PopupEvent::Pumped {
            self.layout_settled.set(false);
            return;
        }
        if ev == PopupEvent::Settings {
            // The gear tab in the candidate list's header opens the Kanmli menu.
            self.show_kanmli_menu();
            return;
        }
        let Some(ctx) = self.state.try_borrow().ok().and_then(|s| s.context.clone()) else {
            return;
        };
        match ev {
            PopupEvent::WheelUp => {
                self.execute(&ctx, Action::Move(-1));
            }
            PopupEvent::WheelDown => {
                self.execute(&ctx, Action::Move(1));
            }
            PopupEvent::Row(row) => {
                let selected = match self.state.try_borrow_mut() {
                    Ok(mut s) if row < s.popup_model_rows() => {
                        s.selected = row.min(s.choice_count().saturating_sub(1));
                        s.navigated = true;
                        true
                    }
                    _ => false,
                };
                if selected {
                    self.commit(&ctx, KANMLI_PICK, None);
                }
            }
            _ => {}
        }
    }

    fn settle_pending(&self, ctx: &ITfContext) {
        if !self
            .state
            .try_borrow()
            .is_ok_and(|s| s.pending_check.is_some())
        {
            return;
        }
        let this = self.to_object();
        let ctx2 = ctx.clone();
        let session: ITfEditSession = EditSession::new(move |ec| {
            settle(&this, &ctx2, ec);
            Ok(())
        })
        .into();
        // SAFETY: read-only edit session on a live context; no state borrow held.
        let _ = unsafe {
            ctx.RequestEditSession(
                self.state.try_borrow().map(|s| s.client_id).unwrap_or(0),
                &session,
                TF_ES_SYNC,
            )
        };
    }

    fn note_host_edit(&self, ctx: &ITfContext) {
        let at = match self.state.try_borrow() {
            Ok(s) if s.history.is_empty() => return,
            Ok(s) => s
                .history
                .last()
                .map(|h| h.start + h.length().saturating_sub(1)),
            Err(_) => return,
        };
        let Some(at) = at else { return };
        if let Ok(mut s) = self.state.try_borrow_mut() {
            for h in &mut s.history {
                if h.start >= at {
                    h.start = h.start.saturating_sub(1);
                }
            }
            s.pending_check = Some(at.saturating_sub(1));
        }
        let _ = ctx;
    }

    // -----------------------------------------------------------------------------------------
    // Edit sessions

    fn run(&self, ctx: &ITfContext, op: DocOp) {
        let Ok(tid) = self.state.try_borrow().map(|s| s.client_id) else {
            return;
        };
        let this = self.to_object();
        let ctx2 = ctx.clone();
        let ran = Rc::new(Cell::new(false));
        let slot: Rc<RefCell<Option<PendingToken>>> = Rc::new(RefCell::new(None));
        let (ran2, slot2) = (ran.clone(), slot.clone());
        let queued =
            matches!(op, DocOp::Relayout).then(|| ClearOnDrop(self.relayout_queued.clone()));
        let in_edit = self.in_edit.clone();
        let session: ITfEditSession = EditSession::new(move |ec| {
            let _queued = queued;
            ran2.set(true);
            drop(slot2.borrow_mut().take());
            let outer = in_edit.replace(true);
            let r = apply(&this, &ctx2, ec, op);
            in_edit.set(outer);
            if let Err(e) = &r {
                diag(&format!("edit session failed: {:#010X}", e.code().0));
            }
            r
        })
        .into();
        // SAFETY: plain COM calls; no state borrow is held (the session may run synchronously).
        unsafe {
            if self.pending.get() == 0 {
                let _ = ctx.RequestEditSession(tid, &session, TF_ES_SYNC | TF_ES_READWRITE);
                if ran.get() {
                    return;
                }
            }
            *slot.borrow_mut() = Some(PendingToken::arm(&self.pending));
            let hr = ctx.RequestEditSession(tid, &session, TF_ES_ASYNC | TF_ES_READWRITE);
            if !matches!(hr, Ok(h) if h.is_ok()) && !ran.get() {
                drop(slot.borrow_mut().take());
                diag("edit session refused by the app");
            }
        }
    }
}

impl State {
    fn popup_model_rows(&self) -> usize {
        match self.popup_model() {
            PopupModel::List(m) => m.rows.len(),
            _ => 0,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Document operations (inside an edit session with cookie `ec`)

fn apply(
    this: &TextService_Impl,
    ctx: &ITfContext,
    ec: u32,
    op: DocOp,
) -> windows::core::Result<()> {
    // SAFETY (whole fn): COM calls on live TSF objects inside a granted edit session.
    unsafe {
        match op {
            DocOp::Preview => {
                let (comp, comp_ctx, atom, text, known) = match this.state.try_borrow() {
                    Ok(s) if !s.composing() => return Ok(()),
                    Ok(s) => (
                        s.composition.clone(),
                        s.comp_ctx.clone(),
                        s.attr_input,
                        utf16(&s.preview_text()),
                        s.rect_known,
                    ),
                    Err(_) => return Ok(()),
                };
                let mut restarted = comp.is_none();
                let mut range = None;
                if let Some(c) = &comp {
                    let here = comp_ctx.as_ref().is_none_or(|cc| same_object(cc, ctx));
                    if here {
                        range = c
                            .GetRange()
                            .ok()
                            .filter(|r| r.SetText(ec, 0, &text).is_ok());
                    }
                    if range.is_none() {
                        if here {
                            let _ = c.EndComposition(ec);
                        }
                        if let Ok(mut s) = this.state.try_borrow_mut() {
                            s.composition = None;
                            s.comp_ctx = None;
                        }
                        restarted = true;
                        diag("preview: composition lost; restarted");
                    }
                }
                if range.is_none() {
                    range = start_composition(this, ctx, ec)
                        .filter(|r| r.SetText(ec, 0, &text).is_ok());
                }
                match range {
                    Some(range) => {
                        set_attr(ctx, ec, &range, atom);
                        set_caret_end(ctx, ec, &range);
                        if anchor::requery_on_preview(false, known, restarted) {
                            update_text_rect(this, ctx, ec, &range, false);
                        }
                    }
                    None => {
                        if let Some(sel) = selection_range(ctx, ec) {
                            update_text_rect(this, ctx, ec, &sel, false);
                        }
                    }
                }
                this.relayout_budget.set(RELAYOUT_BUDGET);
                this.layout_settled.set(false);
                this.show_popup();
            }
            DocOp::Relayout => {
                let (comp, before) = match this.state.try_borrow() {
                    Ok(s) if s.composing() => (s.composition.clone(), s.text_rect),
                    _ => return Ok(()),
                };
                if let Some(range) = comp.and_then(|c| c.GetRange().ok()) {
                    update_text_rect(this, ctx, ec, &range, true);
                    let moved = this.state.try_borrow().is_ok_and(|s| s.text_rect != before);
                    if moved {
                        this.show_popup();
                    } else {
                        this.layout_settled.set(true);
                        if let Ok(s) = this.state.try_borrow() {
                            if let Some(p) = &s.popup {
                                p.post_marker();
                            }
                        }
                    }
                }
            }
            DocOp::Commit { text, suffix, meta } => {
                let inserted = text.len() + suffix.len();
                let comp = this
                    .state
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut s| s.composition.take());
                let comp_ctx = this
                    .state
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut s| s.comp_ctx.take());
                let here = comp_ctx.as_ref().is_none_or(|cc| same_object(cc, ctx));
                let written = comp.as_ref().filter(|_| here).and_then(|comp| {
                    let range = comp.GetRange().ok()?;
                    range.SetText(ec, 0, &text).ok()?;
                    clear_attr(ctx, ec, &range);
                    set_caret_end(ctx, ec, &range);
                    Some(())
                });
                if let Some(comp) = &comp {
                    let _ = comp.EndComposition(ec);
                }
                match (comp, written) {
                    (Some(_), Some(())) => {
                        if !suffix.is_empty() {
                            insert_at_caret(ctx, ec, &suffix)?;
                        }
                    }
                    (Some(_), None) => {
                        diag("commit: composition lost; inserted at the caret");
                        let all: Vec<u16> = text.into_iter().chain(suffix).collect();
                        if !all.is_empty() {
                            insert_at_caret(ctx, ec, &all)?;
                        }
                    }
                    (None, _) => {
                        let all: Vec<u16> = text.into_iter().chain(suffix).collect();
                        if !all.is_empty() {
                            insert_at_caret(ctx, ec, &all)?;
                        }
                    }
                }
                note_commit(this, ctx, ec, inserted, meta);
            }
            DocOp::Finalize => {
                let comp = this.state.try_borrow_mut().ok().and_then(|mut s| {
                    s.comp_ctx = None;
                    s.composition.take()
                });
                if let Some(comp) = comp {
                    if let Ok(range) = comp.GetRange() {
                        clear_attr(ctx, ec, &range);
                    }
                    let _ = comp.EndComposition(ec);
                }
                finalize_learning(this);
            }
            DocOp::Insert { text, check } => {
                insert_at_caret(ctx, ec, &text)?;
                if check {
                    let caret = caret_pos(ctx, ec);
                    if let (Some(caret), Ok(mut s)) = (caret, this.state.try_borrow_mut()) {
                        s.pending_check = Some(caret);
                    }
                }
                settle(this, ctx, ec);
            }
            DocOp::ReEdit { expect } => {
                let Some(sel) = selection_range(ctx, ec) else {
                    return Ok(());
                };
                let caret = sel.IsEmpty(ec).map(|b| b.as_bool()).unwrap_or(false);
                let mut restored = false;
                if caret && !expect.is_empty() {
                    let r = sel.Clone()?;
                    let mut moved = 0i32;
                    r.ShiftStart(ec, -(expect.len() as i32), &mut moved, std::ptr::null())?;
                    if moved.unsigned_abs() as usize == expect.len() {
                        let mut buf = vec![0u16; expect.len() + 1];
                        let mut got = 0u32;
                        r.GetText(ec, 0, &mut buf, &mut got)?;
                        if buf[..got as usize] == expect[..] {
                            r.SetText(ec, 0, &[])?;
                            restored = true;
                        }
                    }
                }
                if restored {
                    return apply(this, ctx, ec, DocOp::Preview);
                }
                if let Ok(mut s) = this.state.try_borrow_mut() {
                    s.list = CandidateList::default();
                    s.selected = 0;
                    s.expanded = false;
                    // The reopened word was erased to nothing: wait for its retyped spelling.
                    if let Some(r) = s.reopened.take() {
                        s.erased = Some(Recent {
                            time: Instant::now(),
                            edited_at: None,
                            ..r
                        });
                    }
                }
                this.hide_popup();
                if caret {
                    let r = sel.Clone()?;
                    let mut moved = 0i32;
                    r.ShiftStart(ec, -1, &mut moved, std::ptr::null())?;
                    r.SetText(ec, 0, &[])?;
                } else {
                    sel.SetText(ec, 0, &[])?;
                }
            }
        }
    }
    Ok(())
}

/// Composer.swift `noteCommit`: learn a correction if this word replaced a recent one, and remember
/// the committed word so a later in-place edit can teach the final word.
fn note_commit(
    this: &TextService_Impl,
    ctx: &ITfContext,
    ec: u32,
    inserted: usize,
    meta: Option<CommitMeta>,
) {
    // SAFETY: COM calls inside the granted edit session.
    unsafe {
        let Some(caret) = caret_pos(ctx, ec) else {
            return;
        };
        let start = caret.saturating_sub(inserted);
        let (was_reopened, was_erased, learns) = {
            let Ok(mut s) = this.state.try_borrow_mut() else {
                return;
            };
            let reopened = s.reopened.take();
            let erased = s.erased.take();
            s.joiner_end = None;
            let learns = s.settings.learning && !s.secure_mode && s.scope.1 == ScopeClass::Normal;
            (reopened, erased, learns)
        };
        let fin =
            read_text(ctx, ec, start, inserted).map(|t| t.trim_end_matches('\u{200F}').to_string());
        let now = Instant::now();
        if learns {
            if let Some(o) = &was_reopened {
                // Route a: the reopened word was re-chosen or retyped.
                if let Some(fin) = &fin {
                    if is_arabic_word(fin) && fin != &o.word {
                        with_kanmli(|kn| kn.learn_correction(&o.key, &o.word, fin));
                    }
                }
            } else if let Some(e) = &was_erased {
                // Route c: a reopened word was erased and a new spelling typed in its place.
                if let Some(fin) = &fin {
                    if is_arabic_word(fin)
                        && start == e.start
                        && now.duration_since(e.time) <= HISTORY_WINDOW
                    {
                        with_kanmli(|kn| kn.learn_correction(&e.key, &e.word, fin));
                    }
                }
            } else if let Some(m) = &meta {
                // Route c': a recent word was selected and typed over.
                let i = this.state.try_borrow().ok().and_then(|s| {
                    s.history.iter().rposition(|h| {
                        h.start == start && now.duration_since(h.time) <= HISTORY_WINDOW
                    })
                });
                if let Some(i) = i {
                    let (old_key, old_word, old_len) = {
                        let Ok(s) = this.state.try_borrow() else {
                            return;
                        };
                        let h = &s.history[i];
                        (h.key.clone(), h.word.clone(), h.length())
                    };
                    let after =
                        read_text(ctx, ec, caret, old_len).unwrap_or_else(|| old_word.clone());
                    if after != old_word {
                        with_kanmli(|kn| kn.learn_correction(&old_key, &old_word, &m.word));
                    }
                    if let Ok(mut s) = this.state.try_borrow_mut() {
                        if i < s.history.len() {
                            s.history.remove(i);
                        }
                    }
                }
            }
        }
        // Shift the history for the inserted text and remember this word.
        if let Ok(mut s) = this.state.try_borrow_mut() {
            for h in &mut s.history {
                if h.start > start || (h.start == start && inserted > 0) {
                    h.start += inserted;
                }
            }
            if let Some(m) = meta {
                if m.arabic && !m.key.is_empty() {
                    s.history.push(Recent {
                        key: m.key,
                        original: m.word.clone(),
                        word: m.word,
                        start,
                        time: Instant::now(),
                        edited_at: None,
                    });
                }
            }
            s.history
                .retain(|h| now.duration_since(h.time) <= HISTORY_WINDOW);
            if s.history.len() > HISTORY_SIZE {
                let excess = s.history.len() - HISTORY_SIZE;
                s.history.drain(..excess);
            }
        }
        finalize_learning(this);
    }
}

/// Re-read the word around `at` after an edit inside it (Composer.swift `settle`).
fn settle(this: &TextService_Impl, ctx: &ITfContext, ec: u32) {
    // SAFETY: COM calls inside the granted edit session.
    unsafe {
        let at = this
            .state
            .try_borrow_mut()
            .ok()
            .and_then(|mut s| s.pending_check.take());
        let Some(at) = at else {
            return;
        };
        let Some((start, word)) = word_around(ctx, ec, at) else {
            return;
        };
        let end = start + word.encode_utf16().count();
        if let Ok(mut s) = this.state.try_borrow_mut() {
            if let Some(i) = s
                .history
                .iter()
                .rposition(|h| h.start <= end && start <= h.start + h.length() + 1)
            {
                if s.history[i].word != word {
                    s.history[i].word = word;
                    s.history[i].start = start;
                    s.history[i].edited_at = Some(Instant::now());
                }
            }
        }
        finalize_learning(this);
    }
}

fn finalize_learning(this: &TextService_Impl) {
    let learns = this
        .state
        .try_borrow()
        .is_ok_and(|s| s.settings.learning && !s.secure_mode && s.scope.1 == ScopeClass::Normal);
    if !learns {
        return;
    }
    let mut pairs = Vec::new();
    if let Ok(mut s) = this.state.try_borrow_mut() {
        let now = Instant::now();
        for h in s.history.iter_mut() {
            if let Some(_at) = h.edited_at {
                if h.word != h.original && now.duration_since(h.time) <= HISTORY_WINDOW {
                    pairs.push((h.key.clone(), h.original.clone(), h.word.clone()));
                }
                h.original = h.word.clone();
            }
        }
    }
    for (key, wrong, fin) in pairs {
        with_kanmli(|kn| kn.learn_correction(&key, &wrong, &fin));
    }
}

/// Number of UTF-16 units covered by `range` (read in bounded chunks; never stored or logged).
unsafe fn range_len(range: &ITfRange, ec: u32) -> Option<usize> {
    let r = range.Clone().ok()?;
    let mut total = 0usize;
    loop {
        let mut buf = [0u16; 2048];
        let mut got = 0u32;
        r.GetText(ec, 0, &mut buf, &mut got).ok()?;
        total += got as usize;
        if (got as usize) < buf.len() {
            return Some(total);
        }
        let mut moved = 0i32;
        r.ShiftStart(ec, got as i32, &mut moved, std::ptr::null())
            .ok()?;
        if moved == 0 {
            return Some(total);
        }
    }
}

/// UTF-16 offset of the caret in `ctx` (number of units before the caret).
unsafe fn caret_pos(ctx: &ITfContext, ec: u32) -> Option<usize> {
    let sel = selection_range(ctx, ec)?;
    let r = sel.Clone().ok()?;
    r.Collapse(ec, TF_ANCHOR_START).ok()?;
    let mut moved = 0i32;
    r.ShiftStart(ec, i32::MIN / 2, &mut moved, std::ptr::null())
        .ok()?;
    range_len(&r, ec)
}

/// Build a range covering document UTF-16 offsets `[start, start + len)`.
unsafe fn range_at(ctx: &ITfContext, ec: u32, start: usize, len: usize) -> Option<ITfRange> {
    let sel = selection_range(ctx, ec)?;
    let r = sel.Clone().ok()?;
    r.Collapse(ec, TF_ANCHOR_START).ok()?;
    let mut moved = 0i32;
    r.ShiftStart(ec, i32::MIN / 2, &mut moved, std::ptr::null())
        .ok()?;
    r.ShiftEnd(ec, start as i32, &mut moved, std::ptr::null())
        .ok()?;
    r.Collapse(ec, TF_ANCHOR_END).ok()?;
    if len > 0 {
        r.ShiftEnd(ec, len as i32, &mut moved, std::ptr::null())
            .ok()?;
    }
    Some(r)
}

/// Read up to `len` UTF-16 units starting at document offset `start`.
unsafe fn read_text(ctx: &ITfContext, ec: u32, start: usize, len: usize) -> Option<String> {
    if len == 0 {
        return Some(String::new());
    }
    let r = range_at(ctx, ec, start, len.min(4096))?;
    let mut buf = vec![0u16; len.min(4096) + 1];
    let mut got = 0u32;
    r.GetText(ec, 0, &mut buf, &mut got).ok()?;
    Some(String::from_utf16_lossy(&buf[..got as usize]))
}

/// The whole word token around UTF-16 offset `at` (`Composer.swift wordAround`).
unsafe fn word_around(ctx: &ITfContext, ec: u32, at: usize) -> Option<(usize, String)> {
    let back = at.min(40);
    let before = read_text(ctx, ec, at - back, back).unwrap_or_default();
    let after = read_text(ctx, ec, at, 40).unwrap_or_default();
    let in_word = |c: char| is_arabic_letter(c) || c.is_alphanumeric() || c == '\'';
    let left: String = before
        .chars()
        .rev()
        .take_while(|&c| in_word(c))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let right: String = after.chars().take_while(|&c| in_word(c)).collect();
    let start = at - left.encode_utf16().count();
    Some((start, format!("{left}{right}")))
}

unsafe fn read_char_before(sel: &ITfRange, ec: u32) -> bool {
    let r = sel.Clone().ok().and_then(|r| {
        let mut moved = 0i32;
        r.ShiftStart(ec, -1, &mut moved, std::ptr::null())
            .ok()
            .map(|_| r)
    });
    let Some(r) = r else { return false };
    let mut buf = [0u16; 2];
    let mut got = 0u32;
    if r.GetText(ec, 0, &mut buf, &mut got).is_err() || got == 0 {
        return false;
    }
    char::from_u32(buf[0] as u32).is_some_and(is_arabic_letter)
}

unsafe fn read_char_after(sel: &ITfRange, ec: u32) -> bool {
    let r = sel.Clone().ok().and_then(|r| {
        let mut moved = 0i32;
        r.ShiftEnd(ec, 1, &mut moved, std::ptr::null())
            .ok()
            .map(|_| r)
    });
    let Some(r) = r else { return false };
    let mut buf = [0u16; 2];
    let mut got = 0u32;
    if r.GetText(ec, 0, &mut buf, &mut got).is_err() || got == 0 {
        return false;
    }
    char::from_u32(buf[0] as u32).is_some_and(is_arabic_letter)
}

unsafe fn selection_range(ctx: &ITfContext, ec: u32) -> Option<ITfRange> {
    let ins: ITfInsertAtSelection = ctx.cast().ok()?;
    ins.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[]).ok()
}

unsafe fn start_composition(
    this: &TextService_Impl,
    ctx: &ITfContext,
    ec: u32,
) -> Option<ITfRange> {
    let at = selection_range(ctx, ec)?;
    let cc: ITfContextComposition = ctx.cast().ok()?;
    let sink: ITfCompositionSink = this.to_interface();
    let comp = cc.StartComposition(ec, &at, &sink).ok()?;
    let range = comp.GetRange().ok()?;
    ensure_edit_sink(this, ctx);
    match this.state.try_borrow_mut() {
        Ok(mut s) => {
            s.composition = Some(comp);
            s.comp_ctx = Some(ctx.clone());
        }
        Err(_) => {
            let _ = comp.EndComposition(ec);
            return None;
        }
    }
    Some(range)
}

unsafe fn ensure_edit_sink(this: &TextService_Impl, ctx: &ITfContext) {
    let old = match this.state.try_borrow_mut() {
        Ok(mut s) => {
            if s.edit_sink
                .as_ref()
                .is_some_and(|(c, _)| same_object(c, ctx))
            {
                return;
            }
            (
                s.edit_sink.take(),
                std::mem::replace(&mut s.layout_sink, TF_INVALID_COOKIE),
            )
        }
        Err(_) => return,
    };
    if let (Some((c, cookie)), layout) = old {
        if let Ok(src) = c.cast::<ITfSource>() {
            let _ = src.UnadviseSink(cookie);
            if layout != TF_INVALID_COOKIE {
                let _ = src.UnadviseSink(layout);
            }
        }
    }
    let Ok(src) = ctx.cast::<ITfSource>() else {
        return;
    };
    let unk: windows::core::IUnknown = this.to_interface();
    if let Ok(cookie) = src.AdviseSink(&ITfTextEditSink::IID, &unk) {
        let layout = src
            .AdviseSink(&ITfTextLayoutSink::IID, &unk)
            .unwrap_or(TF_INVALID_COOKIE);
        match this.state.try_borrow_mut() {
            Ok(mut s) => {
                s.edit_sink = Some((ctx.clone(), cookie));
                s.layout_sink = layout;
            }
            Err(_) => {
                let _ = src.UnadviseSink(cookie);
                if layout != TF_INVALID_COOKIE {
                    let _ = src.UnadviseSink(layout);
                }
            }
        }
    }
}

unsafe fn selection_outside(ctx: &ITfContext, ec: u32, comp: &ITfComposition) -> bool {
    let Ok(cr) = comp.GetRange() else {
        return false;
    };
    let mut sel = [TF_SELECTION::default()];
    let mut n = 0u32;
    if ctx
        .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut n)
        .is_err()
        || n == 0
    {
        return false;
    }
    let [sel] = sel;
    let Some(range) = ManuallyDrop::into_inner(sel.range) else {
        return false;
    };
    let before = range
        .CompareStart(ec, &cr, TF_ANCHOR_START)
        .is_ok_and(|c| c < 0);
    let after = range
        .CompareEnd(ec, &cr, TF_ANCHOR_END)
        .is_ok_and(|c| c > 0);
    before || after
}

unsafe fn insert_at_caret(ctx: &ITfContext, ec: u32, text: &[u16]) -> windows::core::Result<()> {
    let ins: ITfInsertAtSelection = ctx.cast()?;
    let range = ins.InsertTextAtSelection(ec, Default::default(), text)?;
    set_caret_end(ctx, ec, &range);
    Ok(())
}

unsafe fn set_caret_end(ctx: &ITfContext, ec: u32, range: &ITfRange) {
    let Ok(r) = range.Clone() else {
        return;
    };
    if r.Collapse(ec, TF_ANCHOR_END).is_err() {
        return;
    }
    let sel = [TF_SELECTION {
        range: ManuallyDrop::new(Some(r)),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: false.into(),
        },
    }];
    let _ = ctx.SetSelection(ec, &sel);
    let [s] = sel;
    drop(ManuallyDrop::into_inner(s.range));
}

unsafe fn set_attr(ctx: &ITfContext, ec: u32, range: &ITfRange, atom: i32) {
    if atom == 0 {
        return;
    }
    if let Ok(prop) = ctx.GetProperty(&GUID_PROP_ATTRIBUTE) {
        let v = VARIANT::from(atom);
        let _ = prop.SetValue(ec, range, &v);
    }
}

unsafe fn clear_attr(ctx: &ITfContext, ec: u32, range: &ITfRange) {
    if let Ok(prop) = ctx.GetProperty(&GUID_PROP_ATTRIBUTE) {
        let _ = prop.Clear(ec, range);
    }
}

/// Screen rectangle of `range` for popup placement, with caret / cursor fallbacks.
unsafe fn update_text_rect(
    this: &TextService_Impl,
    ctx: &ITfContext,
    ec: u32,
    range: &ITfRange,
    follow: bool,
) {
    let mut owner = HWND::default();
    let mut app = None;
    if let Ok(view) = ctx.GetActiveView() {
        owner = view.GetWnd().unwrap_or_default();
        let mut rc = RECT::default();
        let mut clipped = BOOL::from(false);
        if view.GetTextExt(ec, range, &mut rc, &mut clipped).is_ok() {
            let r = (rc.left, rc.top, rc.right, rc.bottom);
            let on_screen = [(rc.left, rc.top), (rc.right, rc.bottom)]
                .iter()
                .any(|&(x, y)| {
                    !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_invalid()
                });
            if anchor::plausible(r) && on_screen {
                app = Some(r);
            }
        }
    }
    let known = this
        .state
        .try_borrow()
        .ok()
        .filter(|s| s.rect_known)
        .map(|s| s.text_rect);
    let known = known.map(|k| (k.left, k.top, k.right, k.bottom));
    let rc;
    let choice = anchor::choose(app, known);
    if follow && choice == anchor::Anchor::Fallback {
        return;
    }
    if let anchor::Anchor::App((left, top, right, bottom))
    | anchor::Anchor::Keep((left, top, right, bottom)) = choice
    {
        rc = RECT {
            left,
            top,
            right,
            bottom,
        };
    } else {
        let mut gti = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if GetGUIThreadInfo(0, &mut gti).is_ok() && !gti.hwndCaret.is_invalid() {
            let mut tl = POINT {
                x: gti.rcCaret.left,
                y: gti.rcCaret.top,
            };
            let mut br = POINT {
                x: gti.rcCaret.right,
                y: gti.rcCaret.bottom,
            };
            let _ = ClientToScreen(gti.hwndCaret, &mut tl);
            let _ = ClientToScreen(gti.hwndCaret, &mut br);
            rc = RECT {
                left: tl.x,
                top: tl.y,
                right: br.x,
                bottom: br.y,
            };
        } else {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            rc = RECT {
                left: pt.x,
                top: pt.y,
                right: pt.x + 1,
                bottom: pt.y + 20,
            };
        }
    }
    if owner.is_invalid() {
        owner = GetFocus();
    }
    if !owner.is_invalid() {
        owner = GetAncestor(owner, GA_ROOT);
    }
    if let Ok(mut s) = this.state.try_borrow_mut() {
        s.text_rect = rc;
        s.rect_known |= app.is_some();
        s.owner_hwnd = owner;
    }
}
