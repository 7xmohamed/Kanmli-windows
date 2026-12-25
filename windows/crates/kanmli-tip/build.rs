//! Windows resources for the Kanmli TIP DLL: brand/mode icon and VERSIONINFO.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=res");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let rc = version_rc(
        "Kanmli Arabic keyboard (TSF text input processor)",
        "kanmli_tip.dll",
        0x2, // VFT_DLL
    );
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("kanmli_tip.rc");
    std::fs::write(&out, rc).unwrap();
    embed_resource::compile_for_everything(&out, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}

fn res(name: &str) -> String {
    std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("res")
        .join(name)
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .replace(r"\\?\", "")
        .replace('\\', r"\\")
}

fn version_rc(description: &str, file: &str, file_type: u32) -> String {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap();
    let nums: Vec<u16> = version
        .split(['.', '-'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let (a, b, c) = (nums[0], nums[1], nums[2]);
    let brand = res("brand.ico");
    format!(
        r#"#pragma code_page(65001)
101 ICON "{brand}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE {file_type:#x}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Kanmli"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{file}"
      VALUE "LegalCopyright", "Copyright 2026 Kanmli contributors. Apache-2.0"
      VALUE "OriginalFilename", "{file}"
      VALUE "ProductName", "Kanmli"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
