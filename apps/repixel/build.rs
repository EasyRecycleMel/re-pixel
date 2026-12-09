//! Windows only: puts RePixel's icon and version details inside `repixel.exe`, so Explorer, the taskbar, the Start
//! menu and Alt-Tab show them. For every other target this does nothing.
//!
//! The resource compiler comes with the Windows SDK. Without one (a check from a Mac, say) the program still builds,
//! with a warning; `REPIXEL_REQUIRE_WINRES=1`, which `packaging/windows/package.ps1` sets, makes that an error.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/repixel.ico");
    println!("cargo:rerun-if-env-changed=REPIXEL_REQUIRE_WINRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let icon = Path::new(&manifest).join("../../assets/app-icon/repixel.ico");
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(&icon.to_string_lossy())
        .set("ProductName", "RePixel")
        .set("FileDescription", "RePixel")
        .set("LegalCopyright", "Copyright (c) 2026 the RePixel contributors. MIT OR Apache-2.0.")
        .set("OriginalFilename", "repixel.exe")
        .set("InternalName", "repixel");
    if let Err(error) = resource.compile() {
        if std::env::var_os("REPIXEL_REQUIRE_WINRES").is_some() {
            eprintln!("repixel.exe's icon and version details could not be added: {error}");
            std::process::exit(1);
        }
        println!("cargo:warning=repixel.exe has no icon or version details inside it: {error}");
    }
}
