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

## Untested (needs a human on real Windows)

The harness types through the TIP's key sink in a RichEdit; it cannot see what a real app's window
shows or how the candidate popup feels, so `windows/TESTING.md` still needs a human run: typing in
Notepad/Word/Chromium/Start search, the AZERTY digit row on a physical keyboard, learning after
corrections in place, and uninstall. In particular v0.6.0 needs a human to confirm:

- the taskbar shows **one** Kanmli language indicator after installing the new MSI (upgrade over
  0.5.1), and clicking it switches keyboards;
- the installer's layout page and finish-page test window, and that a QWERTY user can type
  `wach 3ndek` after choosing **US / UK (QWERTY)**;
- the gear tab in the candidate popup opens the menu on a real desktop.

**Owner report (2026-12-25):** after installing the v0.5.0 MSI, "it works well" - Kanmli typing
works on the owner's Windows machine. Which specific apps and menu items were exercised was not
recorded; the remaining checklist items above are still unconfirmed.

**Owner bug report (2026-12-25):** the v0.5.0 install added keyboards they did not ask for
(English (US): US; Arabic (Saudi Arabia): US) because enabling the TIP under ar-SA - a language
they did not have - made Windows create the language and pull in its default layouts. Fixed in
v0.5.1 by registering under ar-MA (0x1801) so enabling adds only the tip. On the owner's PC the
leftovers were removed by hand (loaded layouts unloaded; Preload values with layout data
00000401/d0010401 deleted and the rest renumbered; final state: exactly their two languages and
two layouts).

**Owner bug reports (v0.6.0 work):** (1) the taskbar showed two identical "t3" icons next to Wi-Fi;
root cause: Windows draws the branding icon and our `GUID_LBI_INPUTMODE` mode icon side by side, and
both used the same `brand.ico`; fixed by removing the language-bar item. (2) a QWERTY user could
not use Kanmli: `is_fr` treated every French-language layout as AZERTY, and Follow took the first
non-RTL HKL rather than the user's active Latin layout; fixed by checking the layout id only for
French France AZERTY, and by an explicit layout choice + test window.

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
