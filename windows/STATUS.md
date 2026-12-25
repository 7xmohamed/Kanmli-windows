# Kanmli Windows — status

Updated: 2026-12-25 (Kanmli 0.5.0, CI run 51693167154 green).

## Done

- **New identities**: CLSID `{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}`, profile GUID
  `{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}`, UpgradeCode `{9D5B8F2E-…}` — no clash with Type3arabi
  (unit test `ids::distinct_from_type3arabi`; CI smoke test asserts Type3arabi's CLSID is untouched).
- **One Arabic entry**: "Arabic (Saudi Arabia) · Kanmli" (ar-SA), registered through TSF APIs only.
- **Darija typing with candidates** (first milestone): typed API over `core/`, Space commits the
  highlighted word, Enter no space, ↓↑ Tab PageUp/Down navigation with expansion past 5,
  Alt+1…Alt+9, Esc keeps Latin, Shift+Space Latin+space, Backspace edits and reopens after a commit,
  `,` `;` `?` → `،` `؛` `؟`, numbers stay numbers, click a candidate. Proven in CI over the real
  model: `wach 3ndek lwa9t daba` → `واش عندك الوقت دابا` (`tests/darija.rs`).
- **Dialects**: Darija default; Standard, Egyptian, Levantine, Gulf, Iraqi, Automatic; Ctrl+Shift+D
  switches the last two; badge/footer shows the dialect (`دارجة · Darija`).
- **Learning**: explicit picks/corrections win, plain Space is a weak vote cancelled by reopen or
  correction (120 s window), default word list (`data/default-words.tsv`), writing profiles base.
- **Layouts**: French AZERTY and US QWERTY built-in scan-code tables (independent of the loaded
  Windows layout), "follow my last Latin keyboard" via the loaded Latin HKL, AZERTY digit-row option
  (2 3 5 6 7 8 9 without Shift, Shift gives é " ( - è _ ç, `'` stays `'` except inside numbers).
- **Small menu** on the input indicator (no Tauri app): dialects, letters layout, digit row,
  learning, Recently learned, Forget, dark candidate window, About, hide icon.
- **TSF safety rules kept** (vendored AGENTS.md R1–R10): no panic across COM, safe passthrough after
  a panic, no global hooks, registry only via TSF/COM registration, input-scope gating (passwords/
  PINs/numbers Latin-only, IS_PRIVATE learns nothing), no network code, no typed text in logs.
- **Installer**: WiX MSI per machine, x64 + x86 DLLs, model SHA-256 checked
  (`ee62d19a…` = `scripts/fetch-model.sh`), LICENSE/NOTICE/MODEL-LICENSE (CC BY-NC-SA 4.0)/
  TYPE3ARABI-NOTICE/DATASETS/COPYRIGHT shipped. `dev-install.ps1` / `dev-uninstall.ps1` add and
  remove **only Kanmli's own ar-SA tip** (the upstream `$ar.InputMethodTips.Clear()` trap is fixed).
- **Runtime proof**: `examples/kanmli_harness.rs` runs the TIP inside a real TSF host (RichEdit +
  `ITfThreadMgr`, nothing registered) and feeds real key events through the key sink — the same
  idea as the vendored `tsf_harness`. It runs in CI.

## CI evidence (run 51693167154, windows-latest)

- Model OK: `target/type3arabi.dat (ee62d19aba4c64818ff0bbabcc7d2db9a3abcd8bb629da4fba5982de8a47a9bb)`.
- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` green, including the Darija test.
- **TSF host harness** (`examples/kanmli_harness.rs`, real RichEdit + `ITfThreadMgr`, nothing
  registered): `0 scenario(s) failed` —
  - tray button + right-click menu (Dialect 7, Letters 3, digit row, learning, About, Hide);
  - popup owned by the host window and following the host window's move;
  - `wach 3ndek lwa9t daba ` → `واش عندك الوقت دابا ` (first milestone);
  - `daba ,` → `دابا ،`; `2026 ` → `2026 `; `daba⏎` → `دابا`;
  - Esc keeps Latin; Shift+Space keeps Latin + a space;
  - click on candidate 2 commits it (with a space) and learning makes it first on retype;
  - Ctrl+Shift+D → standard Arabic (`mata` → `متى`) and back to Darija (`wach` → `واش`).
- MSI validation: all checks PASS (payload, PE machine 0x8664 / 0x14C, model SHA, regsvr32 actions).
- TSF smoke test: regsvr32 register/unregister leaves exactly one `0x00000401` profile under
  Kanmli's CLSID and nothing behind.
- Artifact `Kanmli-MSI` (≈21 MB) uploaded.

## Untested (needs a human on real Windows)

The harness types through the TIP's key sink in a RichEdit; it cannot see what a real app's window
shows or how the tray menu feels, so `windows/TESTING.md` still needs a human run: typing in
Notepad/Word/Chromium/Start search, the AZERTY digit row on a physical keyboard, learning after
corrections in place, and uninstall.

**Owner report (2026-12-25):** after installing the v0.5.0 MSI, "it works well" — Kanmli typing
works on the owner's Windows machine. Which specific apps and menu items were exercised was not
recorded; the remaining checklist items above are still unconfirmed.

**Owner bug report (2026-12-25):** the v0.5.0 install added keyboards they did not ask for
(English (US): US; Arabic (Saudi Arabia): US) because enabling the TIP under ar-SA — a language
they did not have — made Windows create the language and pull in its default layouts. Fixed in
v0.5.1 by registering under ar-MA (0x1801) so enabling adds only the tip. On the owner's PC the
leftovers were removed by hand (loaded layouts unloaded; Preload values with layout data
00000401/d0010401 deleted and the rest renumbered; final state: exactly their two languages and
two layouts).

## Release

- **v0.5.0**: <https://github.com/7xmohamed/Kanmli-windows/releases/tag/v0.5.0> —
  `Kanmli-0.5.0-x64.msi` + `SHA256SUMS.txt` (direct download, no login needed).
- The `publish-release` CI job attaches the build's MSI to the release tagged `v<version>`
  whenever the workflow is run by hand with **Attach the MSI to the GitHub release** checked.

## Missing / next

- Word/Chromium-specific quirks may need the vendored `docs/app-quirks.md` fixes ported
  (edit sessions and popup placement are ported; app-specific behaviours unverified).
- ARM64 build is optional and not set up.
- The tray menu's writing-profile items are engine-backed; a profile file chooser is not wired yet.
- Icons are the upstream IME-style icons; a Kanmli-branded icon can replace `res/brand.ico`.
