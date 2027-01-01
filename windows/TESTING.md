# Kanmli Windows - manual test checklist

CI builds and validates the MSI and TSF registration, but **cannot prove typing works in a real
app**. Run these checks on Windows 10 and 11 (64-bit) after installing `Kanmli-*-x64.msi` or
`dev-install.ps1`, and report results here. Nothing below is marked as passing until someone tests it.

## Setup

- [ ] Upgrading from 0.5.x: close every app that was open during installation (or sign out and
      back in) before checking the taskbar. Old apps keep the old keyboard DLL loaded and can show a
      second `t3` icon until they are restarted.
- [ ] The taskbar shows **one** Kanmli input indicator (the `t3` icon) next to the clock. Clicking it
      lists your keyboards; it is not shown twice.
- [ ] Win+Space shows **Arabic (Morocco) · Kanmli**; your other keyboards are still present.
- [ ] During installation, the **Keyboard layout** page offers French (AZERTY), US / UK (QWERTY) and
      Automatic; choosing one and finishing writes `letters = ...` to
      `%LOCALAPPDATA%\Kanmli\settings.toml`.
- [ ] Ticking **Open the keyboard layout test now** on the finish page opens the test window; it is
      also in the Start Menu as **Kanmli keyboard layout test**.
- [ ] While typing, the candidate list's gear tab (top-left) opens the Kanmli menu (Dialect, Letters,
      Digit row, Learn from my choices, Recently learned, Forget, Dark candidate window, Keyboard
      layout test, About). There is no "Hide this icon".
- [ ] A 32-bit app works too (x86 DLL loaded).

## Verified so far (owner's PC, 2027-01-01, 0.6.0)

- [x] One `t3` taskbar indicator with Kanmli active in Chrome, Explorer, SearchHost and OpenCode
      (after restarting the apps that were running before the upgrade).
- [x] Layout test window Save writes `us`, `french`, `follow`; Follow is the default.
- [x] Installed TIP types `واش عندك` from `wach 3ndek` in both US (QWERTY) and French (AZERTY)
      modes.
- [x] MSI uninstall removes only Kanmli and keeps the other keyboards and user settings.

## Keyboard layout choice and test (QWERTY and AZERTY)

- [ ] Open the layout test window, pick **US / UK (QWERTY)**, press **Save**. Switch to Kanmli with
      Win+Space, click the test box, type `wach 3ndek`: the expected result is `واش عندك`. If the
      letters come out wrong (for example `zqch`), choose the other layout and press Save again.
- [ ] The menu under **Letters** shows the saved choice selected; the **Follow my Windows keyboard**
      entry names the layout Windows currently gives (for example `French (AZERTY)`).
- [ ] On a QWERTY Windows installation, choosing **US / UK (QWERTY)** (or Automatic, if Windows'
      Latin layout is QWERTY) makes `wach 3ndek lwa9t daba` give `واش عندك الوقت دابا`.
- [ ] On AZERTY, choosing **French (AZERTY)** works as before; with **Digit row gives 2 3 5 6 7 8 9
      without Shift** on, typing `3` on the `"` key gives `3`, Shift+that key gives `"`, and the `'`
      key stays `'` for `3'` / `7'`.
- [ ] Turning the digit-row option off restores the raw layout characters.

## First milestone - Darija in Notepad

- [ ] Select Kanmli in Notepad and type `wach 3ndek lwa9t daba` + Space. The Latin stays underlined
      while typing, a candidate list appears under the caret, and the result is
      `واش عندك الوقت دابا` (or a close candidate you can pick).
- [ ] Down / Up / Tab / Shift+Tab / PageDown / PageUp move the highlight; Down past the fifth expands
      the list.
- [ ] Alt+2 ... Alt+9 insert candidate 2 ... 9.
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
      word, then retype the Latin; the corrected word comes first.
- [ ] Menu's **Recently learned…** shows learned pairs; **Forget everything I learned…** clears them
      while keeping the default word list.
- [ ] Writing profiles: a `.kanmli` profile saved on macOS can be loaded from the menu.

## Apps and privacy

- [ ] Notepad, Word, a Chromium browser (address bar and a text field), and Start search.
- [ ] Password / PIN / number fields stay Latin and learn nothing; InPrivate/incognito learns nothing.
- [ ] Disconnect from the network / inspect with a firewall: no network activity from the keyboard.
- [ ] Uninstall removes Kanmli only, keeps other keyboards, and keeps `%LOCALAPPDATA%\Kanmli`.
