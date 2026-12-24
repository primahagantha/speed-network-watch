use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    // Icon + version info ONLY. Never emit RT_MANIFEST: gpui 0.3.0 already embeds
    // gpui.manifest.xml (asInvoker + PerMonitorV2) via its own build script.
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon_path = manifest_dir
        .join("../../assets/icon.ico")
        .canonicalize()
        .expect("assets/icon.ico must exist; run `python scripts/generate-icons.py`");
    let icon_escaped = icon_path.to_string_lossy().replace('\\', "\\\\");

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_owned());
    let mut parts = version
        .split('.')
        .map(|p| p.parse::<u32>().unwrap_or(0).to_string());
    let major = parts.next().unwrap_or_else(|| "0".into());
    let minor = parts.next().unwrap_or_else(|| "0".into());
    let patch = parts.next().unwrap_or_else(|| "0".into());
    let ver_quad = format!("{major},{minor},{patch},0");

    let rc = format!(
        r#"#include <windows.h>
1 ICON "{icon_escaped}"

1 VERSIONINFO
FILEVERSION {ver_quad}
PRODUCTVERSION {ver_quad}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Speed Network Watch Contributors\0"
            VALUE "FileDescription", "Speed Network Watch\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "InternalName", "speed-network-watch\0"
            VALUE "LegalCopyright", "MIT OR Apache-2.0\0"
            VALUE "OriginalFilename", "speed-network-watch.exe\0"
            VALUE "ProductName", "Speed Network Watch\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let rc_path = out_dir.join("speed-network-watch-icon-version.rc");
    fs::write(&rc_path, rc).expect("write generated .rc");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let _ = embed_resource::compile(rc_path, embed_resource::NONE);
    }
}
