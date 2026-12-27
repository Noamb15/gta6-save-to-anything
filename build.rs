//! Puts each app's icon, Windows file details (name, version, author) and manifest into its .exe.

use std::path::Path;

/// Tells Windows that the app never needs admin rights, and which Windows versions it is made for (10 and 11).
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let nums: Vec<u16> = version.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    let (a, b, c) = (nums.first().copied().unwrap_or(0), nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let manifest = Path::new(&out).join("app.manifest");
    std::fs::write(&manifest, MANIFEST).unwrap();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/RELEASE"); // fills in the file's checksum
    }
    for (bin, icon, desc) in [
        ("GTA6-Save-to-Anything", "anything.ico", "GTA VI Save to Anything - PS5 and PC emulator saves"),
        ("gta6save", "gta6save.ico", "GTA VI save converter (command line)"),
    ] {
        let icon_path = Path::new(&root).join("assets").join(icon);
        println!("cargo:rerun-if-changed={}", icon_path.display());
        let rc = format!(
            r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Noamb15"
      VALUE "FileDescription", "{desc}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{bin}"
      VALUE "LegalCopyright", "MIT License - made by Noamb15"
      VALUE "OriginalFilename", "{bin}.exe"
      VALUE "ProductName", "GTA VI Save to Anything"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
            icon = icon_path.display().to_string().replace('\\', "\\\\"),
            manifest = manifest.display().to_string().replace('\\', "\\\\"),
        );
        let rc_path = Path::new(&out).join(format!("{}.rc", bin));
        std::fs::write(&rc_path, rc).unwrap();
        embed_resource::compile_for(&rc_path, [bin], embed_resource::NONE).manifest_required().unwrap();
    }
    println!("cargo:rerun-if-changed=build.rs");
}
