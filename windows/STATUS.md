# Kanmli Windows - status

Updated: 2027-01-01 (Kanmli 0.6.0, CI run 53179475853 green: one taskbar indicator, explicit keyboard
layout choice and layout test window).

## Done

- **New identities**: CLSID `{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}`, profile GUID
  `{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}`, UpgradeCode `{9D5B8F2E-…}` - no clash with Type3arabi
  (unit test `ids::distinct_from_type3arabi`; CI smoke test asserts Type3arabi's CLSID is untouched).
- **One Arabic entry**: "Arabic (Morocco) · Kanmli" (ar-MA), registered through TSF APIs only.
- **Darija typing with candidates** (first milestone): typed API over `core/`, Space commits the
  highlighted word, Enter no space, ↓↑ Tab PageUp/Down navigation with expansion past 5,
  Alt+1…Alt+9, Esc keeps Latin, Shift+Space Latin+space, Backspace edits and reopens after a commit,
  `,` `;` `?` → `،` `؛` `؟`, numbers stay numbers, click a candidate. Proven in CI over the real
  model: `wach 3ndek lwa9t daba` → `واش عندك الوقت دابا` (`tests/darija.rs`).
- **Dialects**: Darija default; Standard, Egyptian, Levantine, Gulf, Iraqi, Automatic; Ctrl+Shift+D
  switches the last two; badge/footer shows the dialect (`دارجة · Darija`).
- **Learning**: explicit picks/corrections win, plain Space is a weak vote cancelled by reopen or
  correction (120 s window), default word list (`data/default-words.tsv`), writing profiles base.
- **Layouts (v0.6.0)**: French AZERTY and US QWERTY built-in scan-code tables, "follow my Windows
  keyboard" via the loaded Latin HKL. The installer's **Keyboard layout** page writes
  `letters = french|us|follow` to `%LOCALAPPDATA%\Kanmli\settings.toml` (via
  `kanmli-hotkey.exe --set-letters`), default `follow`. `kanmli-hotkey.exe --layout-test` opens a
  small Win32 window (radio choice + RichEdit test box + Save), available on the finish page, in the
  Start Menu and from **Keyboard layout test…** in the Kanmli menu. AZERTY digit-row option
  (2 3 5 6 7 8 9 without Shift, Shift gives é " ( - è _ ç, `'` stays `'` except inside numbers).
- **One taskbar indicator (v0.6.0)**: removed the `GUID_LBI_INPUTMODE` language-bar item
  (`ModeButton` in the old `langbar.rs`). Windows' input indicator showed the profile's branding icon
  (`res/brand.ico`, "t3") **and** the mode icon (also "t3"), which produced two identical icons next
  to Wi-Fi. Only Windows' language indicator remains.
- **Small menu (v0.6.0)** in the candidate list's gear tab instead of the taskbar: Switch to my
  Latin keyboard, dialects, Letters (with the detected Follow layout in the label), digit row,
  learning, Recently learned, Forget, dark candidate window, Keyboard layout test, About. No Tauri
  app.
- **TSF safety rules kept** (vendored AGENTS.md R1-R10): no panic across COM, safe passthrough after
  a panic, no global hooks, registry only via TSF/COM registration, input-scope gating (passwords/
  PINs/numbers Latin-only, IS_PRIVATE learns nothing), no network code, no typed text in logs.
- **Installer**: WiX MSI per machine, x64 + x86 DLLs, model SHA-256 checked
  (`ee62d19a…` = `scripts/fetch-model.sh`), LICENSE/NOTICE/MODEL-LICENSE (CC BY-NC-SA 4.0)/
  TYPE3ARABI-NOTICE/DATASETS/COPYRIGHT shipped. Start Menu shortcut for the layout test. The
  `dev-install.ps1` / `dev-uninstall.ps1` pair adds and removes **only Kanmli's own ar-MA tip**
  (the upstream `$ar.InputMethodTips.Clear()` trap is fixed); `dev-install.ps1 -Letters us|french|follow`
  saves a layout choice.
- **Runtime proof**: `examples/kanmli_harness.rs` runs the TIP inside a real TSF host (RichEdit +
  `ITfThreadMgr`, nothing registered) and feeds real key events through the key sink - the same
  idea as the vendored `tsf_harness`. It runs in CI. It now checks that no `GUID_LBI_INPUTMODE`
  language-bar item exists and that the popup's gear tab opens the menu (Dialect 7, Letters 3,
  digit row, learning, layout test, About; no "Hide this icon").

## CI evidence

- v0.5.0 / v0.5.1 CI runs were green for fmt, clippy, tests, harness, MSI validation and the
  regsvr32 smoke test (details in earlier commits/releases).
- v0.6.0 (run 53179475853, windows-latest): `cargo fmt --check`, clippy `-D warnings`, tests green;
  TSF host harness passed twice (automatic layout and explicit `us`), `0 scenario(s) failed` each
  time: PASS no taskbar mode icon, PASS gear tab opens the Kanmli menu (Dialect 7, Letters 3, digit
  row, learning, layout test, About; no "Hide this icon"), PASS popup owner/follow, all typing
  scenarios; MSI validation `All MSI checks passed` including KanmliLayoutDlg, layout radios
  (french/us/follow), default `follow`, SetLetters (`--set-letters`), LaunchLayoutTest
  (`--layout-test`), Start Menu layout test shortcut, payload and model SHA-256; regsvr32
  register/unregister smoke test green; `Kanmli-MSI` artifact uploaded.
- Local checks (stable toolchain, temp target dir): same fmt/clippy/tests; local harness (RichEdit,
  in-process) passed with `KANMLI_HARNESS_LETTERS=us`, `french` and `follow` on an AZERTY PC; the
  hotkey helper's `--set-letters us/follow/bogus` and `--layout-test` window Save button were
  exercised locally in a temp `%LOCALAPPDATA%` sandbox (Save wrote `letters = us` and closed cleanly).

## Verified on real Windows (owner's PC, 2027-01-01)

Windows 11 build 26300, installed from `Kanmli-0.6.0-x64.msi`:

- **Taskbar**: one `t3` input indicator; UI Automation lists one "Tray Input Indicator"
  ("Arabic (Morocco) | Kanmli ..."). Verified with Kanmli active in Chrome, Explorer, SearchHost
  and the restarted OpenCode process.
- **Layout test window (installed binary)**: Save wrote `letters = us`, `french` and `follow`
  correctly; default radio was Follow.
- **Typing through the installed TIP**: real SendInput scan codes into the layout test RichEdit
  produced `واش عندك` (U+0648 U+0627 U+0634 U+0020 U+0639 U+0646 U+062F U+0643) in both
  **US (QWERTY)** and **French (AZERTY)** modes.
- **Uninstall** via `msiexec /x`: product, TIP and CLSID registration, Start Menu shortcut removed;
  other keyboards (French AZERTY under en-US, Arabic 102 AZERTY under ar-MA) kept; user settings kept.
- **Owner report (2027-01-01)**: after the manual 0.6.0 install and restarting apps, "it works
  fine".

**Upgrade note (duplicate icon after upgrading from 0.5.x)**: apps already running during the
upgrade keep the old 0.5.x `kanmli_tip.dll` mapped in memory, and that old code still adds the
removed `GUID_LBI_INPUTMODE` mode icon (tooltip "Kanmli", same `t3` icon), so a second `t3` icon
can appear while that app is focused (seen in OpenCode, started before the reinstall). The 0.6.0
DLL has no language-bar item; a fresh process loads 0.6.0 and shows one indicator. Closing the
old app or signing out and back in loads 0.6.0 everywhere. No code regression; worth telling users
who upgrade over 0.5.x.

## Untested (still needs a human on real Windows)

The harness types through the TIP's key sink in a RichEdit; it cannot see what a real app's window
shows or how the candidate popup feels, so the remaining items in `windows/TESTING.md` still need a
human run: Notepad/Word/Chromium/Start search, the AZERTY digit row on a physical keyboard, 32-bit
apps, learning after corrections in place, and a QWERTY user's own PC.

## Release

- **v0.5.0 / v0.5.1 / v0.6.0**: <https://github.com/7xmohamed/Kanmli-windows/releases>
- The `publish-release` CI job attaches the build's MSI to the release tagged `v<version>`
  whenever the workflow is run by hand with **Attach the MSI to the GitHub release** checked.

## Missing / next

- Word/Chromium-specific quirks may need the vendored `docs/app-quirks.md` fixes ported
  (edit sessions and popup placement are ported; app-specific behaviours unverified).
- ARM64 build is optional and not set up.
- The menu's writing-profile items are engine-backed; a profile file chooser is not wired yet.
- Icons are the upstream IME-style icons; a Kanmli-branded icon can replace `res/brand.ico`.
