//! libv8dark inside the window's executable: `V8DARK_EMBED=<path to libv8dark.so>` at build time
//! (scripts/release.sh) puts the library into `OUT_DIR`; without it the copy is empty and 1C_Studio
//! looks for the library beside itself or in target/ (see `launch::v8dark`).
fn main() {
    println!("cargo:rerun-if-env-changed=V8DARK_EMBED");
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("libv8dark.so");
    let data = match std::env::var_os("V8DARK_EMBED") {
        Some(p) => {
            println!("cargo:rerun-if-changed={}", std::path::Path::new(&p).display());
            std::fs::read(&p).unwrap_or_else(|e| panic!("V8DARK_EMBED {}: {e}", std::path::Path::new(&p).display()))
        }
        None => Vec::new(),
    };
    std::fs::write(out, data).unwrap();
    runtime_libs();
}

/// `ONEC_RUNTIME_LIBS=<dir>` (scripts/release.sh, tools/runtime-libs): the libraries and their licenses in one
/// pack — per file: name length (u16 LE), name, size (u64 LE), bytes; symlinks are stored as files under
/// their own name. Empty without the variable.
fn runtime_libs() {
    println!("cargo:rerun-if-env-changed=ONEC_RUNTIME_LIBS");
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("runtime-libs.pack");
    let mut pack = Vec::new();
    if let Some(dir) = std::env::var_os("ONEC_RUNTIME_LIBS") {
        println!("cargo:rerun-if-changed={}", std::path::Path::new(&dir).display());
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("ONEC_RUNTIME_LIBS: {e}")).flatten().map(|e| e.path()).collect();
        names.sort();
        for p in names {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let data = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            pack.extend((name.len() as u16).to_le_bytes());
            pack.extend(name.as_bytes());
            pack.extend((data.len() as u64).to_le_bytes());
            pack.extend(data);
        }
    }
    std::fs::write(out, pack).unwrap();
}
