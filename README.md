# Kanmli for Windows

**Kanmli** (كنملي, "I dictate" in Darija) is a Windows keyboard for writing Arabic in Latin letters.
Type Arabizi (`wach 3ndek lwa9t daba`) and get Arabic script (واش عندك الوقت دابا). The most likely
word is picked for you, so Space is usually enough. It leans toward Moroccan Darija, with standard
Arabic and four other dialects one shortcut away. It installs as a real Windows keyboard (a TSF text
input processor, x64 and x86), works in every app, and is 100% offline: there is no network code, and
what it learns stays on your PC.

It is a port of [Kanmli for macOS](https://github.com/marouane53/Kanmli) to Windows, sharing the same
Rust core (`core/`) around the open-source [Type3arabi](https://github.com/ArabSeven/type3arabi)
engine. The Windows keyboard is adapted from Type3arabi's own TSF keyboard (vendored in
`vendor/type3arabi-1.1.5`) with new identities, so it never clashes with Type3arabi.

## Install

1. Download **`Kanmli-<version>-x64.msi`** from the
   [Releases](https://github.com/7xmohamed/Kanmli-windows/releases) page and double-click it. Accept
   the SmartScreen prompt ("More info → Run anyway") if it appears; the installer is not code-signed
   yet.
2. The installer needs administrator rights and registers the keyboard for all users. On the
   **Keyboard layout** page choose **French (AZERTY)**, **US / UK (QWERTY)** or **Automatic** (follow
   your Windows keyboard). It adds **only the Kanmli entry under Arabic (Morocco)**, so your other
   languages and keyboards are untouched.
3. Restart apps that are already open (or sign out and back in): a keyboard DLL is loaded per app.
   When upgrading from 0.5.x, close every app that was open during the upgrade (or sign out and back
   in) before checking the taskbar: an old app keeps the previous keyboard DLL loaded and can show a
   second `t3` icon until it is restarted.
4. Press **Win+Space** and choose **Arabic (Morocco) · Kanmli**, then type in Notepad. The taskbar
   shows one Kanmli language indicator (the `t3` input-method icon); click it to switch keyboards.

**Keyboard layout test.** Tick **Open the keyboard layout test now** on the finish page, or open
**Kanmli keyboard layout test** from the Start Menu, or pick **Keyboard layout test...** from the
Kanmli menu. Pick your layout, switch to Kanmli with Win+Space, click the test box and type
`wach 3ndek`: it should become `واش عندك`. If the letters come out wrong (for example `zqch` on a QWERTY
keyboard), pick the other layout and press **Save**; the choice is remembered and applies to the
next word you type.

Uninstall from Settings → Apps. It removes only Kanmli's entry and keeps your learned words
(`%LOCALAPPDATA%\Kanmli`).

## Typing

While you type a word, the Latin stays underlined in the text and a list of Arabic words opens under
it, the best one highlighted.

| Key | What it does |
|---|---|
| Space | insert the highlighted word and a space |
| Enter | insert the highlighted word, no space |
| ↓ ↑, Tab, Shift+Tab | highlight another word (↓ past the fifth shows the whole list) |
| Alt+1 … Alt+9 | insert word 1 … 9 of the list |
| Esc | keep the Latin exactly as typed |
| Shift+Space | keep the Latin as typed, plus a space (for names, French or English words) |
| Backspace | while typing: edit the Latin. Right after a word: the first Backspace removes the space, the second brings the word back with its list |
| `,` `;` `?` | become `،` `؛` `؟` after an Arabic word |
| digits only | a number stays a number (`2026`) |
| Ctrl+Shift+D | switch between the last two dialects you used |
| click a word | insert it |

**Letters and the digit row.** Kanmli translates the keys itself, so French AZERTY and US QWERTY
both work whichever Latin layout Windows has loaded. Pick your layout in the installer, in the
layout test window, or in the Kanmli menu under **Letters**: **French (AZERTY)**, **US (QWERTY)**, or
**Follow my Windows keyboard**. The Kanmli menu is the **gear tab** on the left of the candidate
list's header while you type; the taskbar has only Windows' single language indicator for Kanmli.
On AZERTY, **Digit row gives 2 3 5 6 7 8 9 without Shift** (on by default) makes the keys of
`é " ( - è _ ç` type the digits Arabizi uses, with Shift for the characters; the `'` key stays the
apostrophe (for `3'`, `7'`).

**Right to left.** A keyboard cannot change a text field's direction. Set it in the app (for example
in Word: Ctrl+Shift on the right side of the keyboard; in a browser: right-click → Writing direction).

## Dialects: Darija first

The **Dialect** section of the Kanmli menu (the gear tab in the candidate list's header) offers:

- **Darija (Moroccan)**, the default. Moroccan spelling conventions come first (الخدمة for
  `lkhedma` but لبن for `lben`, بارد for `bared`, كنبغي for `kanbghi`, والو for `walo`).
- **Standard Arabic**: standard spelling first (متى for `mata`, سؤال for `su2al`).
- **Egyptian, Levantine, Gulf, Iraqi**: the engine's model for that dialect, with Kanmli's general
  changes only (not tuned by Kanmli).
- **Automatic**: guesses the dialect from the words you commit.

**Ctrl+Shift+D** switches between the dialect you use and the one you used before (Darija ⇄ Standard
Arabic at first). The choice is remembered. The candidate list shows the dialect at the bottom
(دارجة · Darija).

## What it learns, and how

Kanmli ranks words in layers. From the bottom:

1. **The engine** (Type3arabi's model with Kanmli's changes).
2. **The default word list** that ships with the keyboard (`data/default-words.tsv`): everyday Darija
   words and Moroccan names, each checked by a Darija speaker.
3. **A base writing profile**, if one was loaded.
4. **Your own learning**, which always wins: where you picked, corrected or turned down a word for a
   spelling, the layers under it no longer decide that spelling.

**Your own learning** is on by default (Kanmli menu: **Learn from my choices**). Picking a word (arrows then
Space, Alt+number, or a click) is remembered and comes first next time. A plain Space on the first
word counts only as a light vote, dropped if you change the word right after. Fixing a word
afterwards (Backspace twice to reopen it, or editing it in place) teaches the final word for the
Latin you first typed. The menu's **Recently learned…** lists the last 20 things learned, with a way
to remove one; **Forget everything I learned…** clears your own learning while keeping the base and
the default word list.

**Writing profiles.** The engine can save what it learned as a small text profile (`.kanmli`) another
copy of Kanmli can use as its base. On Windows the profile files are engine-backed but the
save/load dialogs are **not wired into the menu yet** - see [windows/STATUS.md](windows/STATUS.md).

## Privacy

- No network code. Nothing you type leaves your PC.
- What is stored: pairs of (Latin you typed, Arabic word you chose or accepted) and per-day counts,
  in `%LOCALAPPDATA%\Kanmli\user\`.
- Password, PIN and number fields type Latin only and learn nothing; private (InPrivate/incognito)
  fields type Arabic as usual but learn nothing.
- Erase everything with the menu's **Forget everything I learned…**.

## Accuracy

Measured with the same Rust core on the 0.4.1 word lists (nothing learned, no context; expected word
first / among the first three):

| list | Darija | Standard Arabic |
|---|---|---|
| 182 Darija words | **95.1% / 98.9%** | 74.7% / 95.6% |
| 59 standard Arabic words | 86.4% / 96.6% | **91.5% / 98.3%** |
| 60 Darija words written for tuning | 88.3% / 98.3% | 66.7% / 93.3% |

The unmodified Type3arabi 1.1.5 engine gives 89.6% / 96.2% on the Darija list and 83.1% / 96.6% on
the standard list. Every miss: [results/accuracy.md](results/accuracy.md).

## Build from source

Everything is built in **GitHub Actions** (no local install needed): the
[windows workflow](.github/workflows/windows.yml) runs on `windows-latest` on every push - tests (a
Darija typing test over the real model, a TSF-host harness that types through the keyboard into a
RichEdit without installing), the WiX MSI build, static MSI validation, and a register/unregister
smoke test. Run it by hand with **Attach the MSI to the GitHub release** checked and the green
build's MSI is published to the Releases page.

To build locally on Windows you need [rustup](https://rustup.rs) (the toolchain is pinned in
`windows/rust-toolchain.toml`), the Visual Studio Build Tools with the Windows SDK, and WiX 5.0.2
(`dotnet tool install --global wix --version 5.0.2`). Then:

```powershell
.\windows\scripts\fetch-model.ps1                       # downloads the model, checks its SHA-256
cargo test --manifest-path windows\Cargo.toml           # unit + integration tests
powershell -ExecutionPolicy Bypass -File .\windows\scripts\build-installer.ps1
powershell -ExecutionPolicy Bypass -File .\windows\scripts\dev-install.ps1
```

`dev-install.ps1` builds the x64 and x86 DLLs, installs them to `%ProgramFiles%\Kanmli` with the
model, default word list and licence files, registers the keyboard, and adds **only Kanmli's own tip
under Arabic (Morocco)** - it never clears or rebuilds your language list.
`dev-uninstall.ps1` removes only Kanmli's tip (and the ar-SA entry the very first release created).

## The macOS app

The macOS input method this project was ported from is still in the repository (`app/`, `core/`,
`scripts/*.sh`); see [marouane53/Kanmli](https://github.com/marouane53/Kanmli) for macOS build and
install instructions.

## Status and known limits

- CI proves the code builds and the keyboard logic works end-to-end in a real TSF host; the owner
  also verified one taskbar icon, the layout test window and US/AZERTY typing on Windows 11.
  [windows/TESTING.md](windows/TESTING.md) keeps the remaining manual checklist (Notepad, Word,
  browser, Start search, AZERTY digit row, learning, uninstall).
  [windows/STATUS.md](windows/STATUS.md) records what is done, tested and missing.
- Engine limits inherited from the macOS app: prefixes/suffixes the model has not seen (`ma…ch`,
  `-k`, `-ha`), long `i` in Darija (correct the word once and it is remembered), and Egyptian/
  Levantine/Gulf/Iraqi are not tuned.
- Windows-specific: writing-profile save/load dialogs are not wired into the menu yet; the installer
  is not code-signed; ARM64 is not built.

## Licences and credits

- Kanmli's own code: Apache-2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)).
- The engine: [Type3arabi](https://github.com/ArabSeven/type3arabi) 1.1.5 by Hassan Obaida and the
  Type3arabi contributors, Apache-2.0, vendored in `vendor/type3arabi-1.1.5` (with Kanmli's changes,
  see `vendor/patches/kanmli-engine.patch` and `vendor/README.md`), including its TSF keyboard that
  the Windows port adapts.
- The language model `type3arabi.dat`: Type3arabi's, **CC BY-NC-SA 4.0**, credit Type3arabi. It may
  be used for **non-commercial purposes only**, so Kanmli with the model may not be sold. The
  datasets it was learned from are listed in `vendor/type3arabi-1.1.5/NOTICE.md` and `DATASETS.md`;
  the licence and notice files ship in the installer and every release.
