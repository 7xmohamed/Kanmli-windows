import Carbon
import Foundation

/// Turns a key (virtual key code + modifiers) into the character a Latin keyboard layout gives, with
/// `UCKeyTranslate` over that layout's own data. Kanmli does this itself instead of trusting the layout
/// macOS keeps under an input method, so letters follow French AZERTY (or US QWERTY) even when the system
/// would hand over QWERTY or Arabic characters.
final class KeyLayout {
    static let frenchPC = "com.apple.keylayout.French-PC"
    static let us = "com.apple.keylayout.US"

    let id: String
    let name: String
    private let data: Data
    /// Pending dead key (French `^` and `¨`), carried to the next key.
    private var deadKeyState: UInt32 = 0

    init?(id: String) {
        guard let src = KeyLayout.source(id: id),
              KeyLayout.bool(src, kTISPropertyInputSourceIsASCIICapable),
              let p = TISGetInputSourceProperty(src, kTISPropertyUnicodeKeyLayoutData) else { return nil }
        self.id = id
        self.name = KeyLayout.string(src, kTISPropertyLocalizedName) ?? id
        self.data = Unmanaged<CFData>.fromOpaque(p).takeUnretainedValue() as Data
    }

    /// The character(s) for `keyCode`. Empty while a dead key waits for the next key.
    func translate(keyCode: UInt16, shift: Bool = false, option: Bool = false, capsLock: Bool = false) -> String {
        Self.run(data, keyCode, shift, option, capsLock, &deadKeyState)
    }

    /// What `keyCode` gives on its own, without touching the pending dead key.
    func peek(keyCode: UInt16, shift: Bool = false, option: Bool = false) -> String {
        var state: UInt32 = 0
        return Self.run(data, keyCode, shift, option, false, &state)
    }

    private static func run(_ data: Data, _ keyCode: UInt16, _ shift: Bool, _ option: Bool, _ capsLock: Bool,
                            _ deadKeyState: inout UInt32) -> String {
        var mods: UInt32 = 0
        if shift { mods |= UInt32(shiftKey) }
        if option { mods |= UInt32(optionKey) }
        if capsLock { mods |= UInt32(alphaLock) }
        var chars = [UniChar](repeating: 0, count: 8)
        var length = 0
        let status = data.withUnsafeBytes { raw -> OSStatus in
            guard let layout = raw.baseAddress?.assumingMemoryBound(to: UCKeyboardLayout.self) else { return -1 }
            return UCKeyTranslate(layout, keyCode, UInt16(kUCKeyActionDown), (mods >> 8) & 0xFF,
                                  UInt32(LMGetKbdType()), 0, &deadKeyState, chars.count, &length, &chars)
        }
        guard status == noErr else { deadKeyState = 0; return "" }
        return String(utf16CodeUnits: chars, count: length)
    }

    var hasPendingDeadKey: Bool { deadKeyState != 0 }
    func clearDeadKey() { deadKeyState = 0 }

    /// The key code and Shift state that type `ch` (used by tests to press keys by character).
    func key(for ch: Character) -> (code: UInt16, shift: Bool)? {
        for shift in [false, true] {
            for code: UInt16 in 0..<128 where peek(keyCode: code, shift: shift) == String(ch) {
                return (code, shift)
            }
        }
        return nil
    }

    // MARK: - Input sources

    static func source(id: String) -> TISInputSource? {
        let filter = [kTISPropertyInputSourceID as String: id] as CFDictionary
        let list = TISCreateInputSourceList(filter, true)?.takeRetainedValue() as? [TISInputSource]
        return list?.first
    }

    static func string(_ s: TISInputSource, _ key: CFString) -> String? {
        guard let p = TISGetInputSourceProperty(s, key) else { return nil }
        return Unmanaged<CFString>.fromOpaque(p).takeUnretainedValue() as String
    }

    static func bool(_ s: TISInputSource, _ key: CFString) -> Bool {
        guard let p = TISGetInputSourceProperty(s, key) else { return false }
        return CFBooleanGetValue(Unmanaged<CFBoolean>.fromOpaque(p).takeUnretainedValue())
    }

    /// IDs of the enabled keyboard layouts that can type Latin letters (French-PC, US, ABC…).
    static func enabledLatinLayouts() -> [String] {
        let filter = [kTISPropertyInputSourceType as String: kTISTypeKeyboardLayout as String] as CFDictionary
        let list = (TISCreateInputSourceList(filter, false)?.takeRetainedValue() as? [TISInputSource]) ?? []
        return list.filter { bool($0, kTISPropertyInputSourceIsASCIICapable) }.compactMap { string($0, kTISPropertyInputSourceID) }
    }

    /// The selected keyboard source if it is a Latin keyboard layout (not an input method, not Arabic).
    static func currentLatinLayout() -> String? {
        let s = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
        guard string(s, kTISPropertyInputSourceType) == (kTISTypeKeyboardLayout as String),
              bool(s, kTISPropertyInputSourceIsASCIICapable) else { return nil }
        return string(s, kTISPropertyInputSourceID)
    }

    static func isFrench(_ id: String) -> Bool { id.hasPrefix("com.apple.keylayout.French") }
}
