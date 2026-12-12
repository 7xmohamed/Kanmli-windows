import Foundation

/// Preferences, stored in the input method's own defaults domain (`org.kanmli.inputmethod.Kanmli`).
/// Tests point `store` at a scratch suite.
enum Settings {
    static var store: UserDefaults = .standard
    private static var d: UserDefaults { store }

    enum DigitRow: String {
        /// On a layout whose digit row gives symbols without Shift (French AZERTY), the keys of
        /// 2 3 5 6 7 8 9 give digits while Kanmli is on; see `Composer.digitRow`.
        case automatic
        /// Keys give whatever the letters layout gives.
        case off
    }

    /// Which Latin layout gives the letters (Kanmli translates keys itself, see `KeyLayout`).
    enum Letters: String {
        /// The last Latin keyboard selected before Kanmli (French-PC, US…).
        case follow
        case french
        case us
    }

    enum Theme: String { case light, dark }

    /// The dialect of the suggestions. Default: Darija.
    static var dialect: Dialect {
        get { Dialect(key: d.string(forKey: "dialect") ?? "") ?? .darija }
        set { d.set(newValue.key, forKey: "dialect") }
    }

    /// The dialect used before the current one: ⌃⇧D switches between the two. Default: standard Arabic.
    static var previousDialect: Dialect {
        get {
            let p = Dialect(key: d.string(forKey: "previousDialect") ?? "") ?? .standard
            return p != dialect ? p : (dialect == .darija ? .standard : .darija)
        }
        set { d.set(newValue.key, forKey: "previousDialect") }
    }

    /// Choose a dialect; the one it replaces becomes the other end of ⌃⇧D.
    static func choose(_ new: Dialect) {
        let current = dialect
        guard new != current else { return }
        previousDialect = current
        dialect = new
    }

    static var learning: Bool {
        get { d.object(forKey: "learning") as? Bool ?? true }
        set { d.set(newValue, forKey: "learning") }
    }

    static var digitRow: DigitRow {
        get { DigitRow(rawValue: d.string(forKey: "digitRow") ?? "") ?? .automatic }
        set { d.set(newValue.rawValue, forKey: "digitRow") }
    }

    /// Default: French when a French layout is enabled on this Mac, else follow the last Latin keyboard.
    static var letters: Letters {
        get {
            if let s = d.string(forKey: "letters"), let l = Letters(rawValue: s) { return l }
            return KeyLayout.enabledLatinLayouts().contains(where: KeyLayout.isFrench) ? .french : .follow
        }
        set { d.set(newValue.rawValue, forKey: "letters") }
    }

    /// The last Latin keyboard layout selected outside Kanmli (kept up to date by `main.swift`).
    static var lastLatinLayout: String? {
        get { d.string(forKey: "lastLatinLayout") }
        set { d.set(newValue, forKey: "lastLatinLayout") }
    }

    /// The layout ID the letters come from now. Always a Latin (ASCII-capable) layout.
    static func lettersLayoutID() -> String {
        let enabled = KeyLayout.enabledLatinLayouts()
        switch letters {
        case .french:
            if let last = lastLatinLayout, KeyLayout.isFrench(last) { return last }
            return enabled.first(where: KeyLayout.isFrench) ?? KeyLayout.frenchPC
        case .us:
            return KeyLayout.us
        case .follow:
            return lastLatinLayout ?? KeyLayout.currentLatinLayout() ?? enabled.first ?? KeyLayout.us
        }
    }

    /// Light unless the user picks dark in the menu (not taken from the system appearance).
    static var theme: Theme {
        get { Theme(rawValue: d.string(forKey: "theme") ?? "") ?? .light }
        set { d.set(newValue.rawValue, forKey: "theme") }
    }

    /// `defaults write org.kanmli.inputmethod.Kanmli debug -bool true`: log events to
    /// ~/Library/Logs/Kanmli.log. Key codes only, never the characters typed. Off by default.
    static var debug: Bool { d.bool(forKey: "debug") }

    static func log(_ msg: @autoclosure () -> String) {
        guard debug else { return }
        let url = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Logs/Kanmli.log")
        let line = "\(Date()) \(msg())\n"
        if let h = try? FileHandle(forWritingTo: url) {
            h.seekToEndOfFile(); h.write(line.data(using: .utf8)!); try? h.close()
        } else {
            try? line.write(to: url, atomically: true, encoding: .utf8)
        }
    }

    /// Arabic candidates shown before the list is expanded.
    static let collapsedCount = 5
}
