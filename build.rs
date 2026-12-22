//! Puts the icon in the Windows .exe. The MSVC linker takes a .res file directly.
//! After changing icon.ico, rebuild icon.res with `rc` (or windres -O res) from: 1 ICON "icon.ico"

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.res");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}\\assets\\icon.res");
    }
}
