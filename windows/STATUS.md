# Kanmli Windows — status

Updated: 2026-12-25 (Kanmli 0.5.0, CI run 51686042563 green).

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

## CI evidence (run 51686042563, windows-latest)

- Model OK: `target/type3arabi.dat (ee62d19aba4c64818ff0bbabcc7d2db9a3abcd8bb629da4fba5982de8a47a9bb)`.
- `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` green, including the Darija test.
- MSI validation: all checks PASS (payload, PE machine 0x8664 / 0x14C, model SHA, regsvr32 actions).
- TSF smoke test: regsvr32 register/unregister leaves exactly one `0x00000401` profile under
  Kanmli's CLSID and nothing behind.
- Artifact `Kanmli-MSI` (≈21 MB) uploaded.

## Untested (needs a human on real Windows)

Everything in `windows/TESTING.md`: typing in Notepad/Word/Chromium/Start search, the tray menu,
AZERTY digit row on a real keyboard, learning after corrections, uninstall. CI cannot prove typing
works in a live app.

## Missing / next

- Word/Chromium-specific quirks may need the vendored `docs/app-quirks.md` fixes ported
  (edit sessions and popup placement are ported; app-specific behaviours unverified).
- ARM64 build is optional and not set up.
- The tray menu's writing-profile items are engine-backed; a profile file chooser is not wired yet.
- Icons are the upstream IME-style icons; a Kanmli-branded icon can replace `res/brand.ico`.
