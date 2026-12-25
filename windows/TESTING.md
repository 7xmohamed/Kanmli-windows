# Kanmli Windows — manual test checklist

CI builds and validates the MSI and TSF registration, but **cannot prove typing works in a real
app**. Run these checks on Windows 10 and 11 (64-bit) after installing `Kanmli-*-x64.msi` or
`dev-install.ps1`, and report results here. Nothing below is marked as passing until someone tests it.

## Setup

- [ ] Win+Space shows **Arabic (Saudi Arabia) · Kanmli**; your other Arabic (`ar-SA`) keyboards
      (for example Arabic 101) are still present.
- [ ] Right-click the Kanmli input indicator opens the small menu (Dialect, Letters, Digit row,
      Learn from my choices, Recently learned, Forget, Dark candidate window, About, Hide icon).
- [ ] Right-click a 32-bit app too (x86 DLL loaded).

## First milestone — Darija in Notepad

- [ ] Select Kanmli in Notepad and type `wach 3ndek lwa9t daba` + Space. The Latin stays underlined
      while typing, a candidate list appears under the caret, and the result is
      `واش عندك الوقت دابا` (or a close candidate you can pick).
- [ ] ↓ / ↑ / Tab / Shift+Tab / PageDown / PageUp move the highlight; ↓ past the fifth expands the list.
- [ ] Alt+2 … Alt+9 insert candidate 2 … 9.
- [ ] Enter commits without a space; Esc keeps the Latin without a space; Shift+Space keeps the
      Latin plus a space.
- [ ] Backspace while typing edits the Latin; Backspace right after a word deletes the space, and a
      second Backspace reopens the word with its list.
- [ ] `,` `;` `?` become `،` `؛` `؟` after an Arabic word; `2026` stays a number.
- [ ] Clicking a word in the candidate list inserts it.

## Dialects and learning

- [ ] Default dialect is **Darija (Moroccan)**; the candidate window badge shows `دارجة · Darija`.
- [ ] Menu selects Standard Arabic, Egyptian, Levantine, Gulf, Iraqi and Automatic.
- [ ] Ctrl+Shift+D switches between the last two dialects; the choice is remembered after restart.
- [ ] Picking a non-first word (arrows then Space, Alt+number or click), then typing the same Latin
      again, puts that word first.
- [ ] A plain Space on the first word is only a light vote: reopen with Backspace and choose another
      word, then retype the Latin — the corrected word comes first.
- [ ] Right-click menu → **Recently learned…** shows learned pairs; **Forget everything I learned…**
      clears them while keeping the default word list.
- [ ] Writing profiles: a `.kanmli` profile saved on macOS can be loaded from the menu.

## Keyboards

- [ ] Menu → Letters → **US (QWERTY)**: `wach 3ndek` types as expected.
- [ ] Menu → Letters → **French (AZERTY)**: AZERTY letter positions work; with
      **Digit row gives 2 3 5 6 7 8 9 without Shift** on, typing `3` on the `"` key gives `3`,
      Shift+that key gives `"`, and the `'` key stays `'` for `3'` / `7'`.
- [ ] Turning the digit-row option off restores the raw layout characters.
- [ ] Menu → Letters → **Follow my last Latin keyboard** follows Windows' Latin layout.

## Apps and privacy

- [ ] Notepad, Word, a Chromium browser (address bar and a text field), and Start search.
- [ ] Password / PIN / number fields stay Latin and learn nothing; InPrivate/incognito learns nothing.
- [ ] Disconnect from the network / inspect with a firewall: no network activity from the keyboard.
- [ ] Uninstall removes Kanmli only, keeps other keyboards, and keeps `%LOCALAPPDATA%\Kanmli`.
