//! Kanmli's fixed COM / TSF identities. These are NEW GUIDs, never shared with Type3arabi.

/// TIP CLSID `{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}`
pub const CLSID_TIP: u128 = 0x6B1E4C9A_3F2D_4E8B_9A71_2D5C8E7F0B31;
/// Profile GUID `{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}`
pub const GUID_PROFILE: u128 = 0xC4E9A72B_8D16_4F3C_B052_7A1E9D4C6F82;
/// Display attribute: composing preview `{A2D7F513-6E48-4B9A-8C31-5F0B2D7E9A44}`
pub const GUID_DISPLAY_ATTR_INPUT: u128 = 0xA2D7F513_6E48_4B9A_8C31_5F0B2D7E9A44;
/// Preserved key: dialect switch `{4E92A6D1-7C35-4B08-8F2A-6D1B9E5C3A73}`
pub const GUID_PRESERVED_SWITCH: u128 = 0x4E92A6D1_7C35_4B08_8F2A_6D1B9E5C3A73;
/// MSI UpgradeCode `{9D5B8F2E-4A71-4C36-8E09-1B7D3F6A2C54}`
pub const MSI_UPGRADE_CODE: u128 = 0x9D5B8F2E_4A71_4C36_8E09_1B7D3F6A2C54;

/// Profile description shown in the Windows language switcher.
pub const PROFILE_DESCRIPTION: &str = "Kanmli";

/// Registered under ar-MA (0x1801), so Kanmli appears inside the user's existing Arabic (Morocco)
/// language and enabling it adds no language and no extra keyboard layout. (ar-SA, 0x0401, was the
/// first choice: Windows then created a new language and pulled in its default layouts.)
pub const LANGID: u16 = 0x1801;

/// LANGIDs earlier builds registered the profile under. `DllUnregisterServer` removes the profile
/// from all of them so old installs are cleaned.
pub const LEGACY_LANGIDS: [u16; 2] = [0x1801, 0x0401];

/// `dwExtraInfo` tag for re-injected keys: "KMLI".
pub const REINJECT_MAGIC: usize = 0x4B4D_4C49;

/// Format a GUID as registry text `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
pub fn guid_string(g: u128) -> String {
    let h = format!("{g:032X}");
    format!(
        "{{{}-{}-{}-{}-{}}}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_from_type3arabi() {
        assert_ne!(CLSID_TIP, 0x8A4B9277_1E2E_45E0_92A2_83FED833D8BF);
        assert_ne!(GUID_PROFILE, 0x90D49398_54D3_4F08_9C15_0B38D0820A87);
        assert_ne!(MSI_UPGRADE_CODE, 0xC71F4AAE_43FF_47DA_B6F0_582B0611BAF6);
        assert_eq!(
            guid_string(CLSID_TIP),
            "{6B1E4C9A-3F2D-4E8B-9A71-2D5C8E7F0B31}"
        );
        assert_eq!(
            guid_string(GUID_PROFILE),
            "{C4E9A72B-8D16-4F3C-B052-7A1E9D4C6F82}"
        );
        assert_eq!(LANGID & 0x3FF, 0x01);
        assert!(LEGACY_LANGIDS.iter().all(|l| l & 0x3FF == 0x01));
        assert!(LEGACY_LANGIDS.contains(&LANGID));
    }
}
