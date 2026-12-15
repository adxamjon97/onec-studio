//! Windows: icon and version info of the exe (also when cross-compiling with mingw-w64).
fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("../../assets/icon.ico").is_file() {
            res.set_icon("../../assets/icon.ico");
        }
        res.set("ProductName", "1C Studio");
        res.set("FileDescription", "1C Studio: bases, releases, conversion, .1CD reading and code checks of 1C");
        if let Err(e) = res.compile() {
            println!("cargo:warning=exe icon is not embedded: {e}");
        }
    }
}
