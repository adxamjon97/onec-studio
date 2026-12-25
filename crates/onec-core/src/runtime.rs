//! Libraries 1C asks for under names some systems do not have (`libwoff2dec.so.1.0.2`: Debian ships it,
//! Arch has 1.0.3, Fedora names it otherwise): built into the window by the release (tools/runtime-libs, MIT,
//! licenses beside them), written once to the cache folder, and given to 1C through `LD_LIBRARY_PATH` —
//! only the ones the system lacks, so the system's own libraries win.

use std::path::{Path, PathBuf};

const PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/runtime-libs.pack"));

/// Files of a pack: (name, bytes).
pub fn unpack(pack: &[u8]) -> Vec<(String, &[u8])> {
    let mut out = vec![];
    let mut at = 0usize;
    while at + 2 <= pack.len() {
        let n = u16::from_le_bytes([pack[at], pack[at + 1]]) as usize;
        let Some(name) = pack.get(at + 2..at + 2 + n) else { break };
        let at8 = at + 2 + n;
        let Some(size) = pack.get(at8..at8 + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize) else { break };
        let Some(data) = pack.get(at8 + 8..at8 + 8 + size) else { break };
        out.push((String::from_utf8_lossy(name).into_owned(), data));
        at = at8 + 8 + size;
    }
    out
}

/// The library names of the pack built into this program (empty in a developer build).
pub fn bundled() -> Vec<String> {
    unpack(PACK).into_iter().map(|(n, _)| n).filter(|n| n.contains(".so")).collect()
}

/// Where the system keeps libraries (and what `ldconfig -p` lists).
fn system_has(soname: &str) -> bool {
    const DIRS: [&str; 8] = ["/usr/lib/x86_64-linux-gnu", "/lib/x86_64-linux-gnu", "/usr/lib64", "/lib64", "/usr/lib", "/lib", "/usr/local/lib", "/usr/local/lib64"];
    DIRS.iter().any(|d| Path::new(d).join(soname).exists())
}

/// The pack written to `cache` (once per content).
fn extract(pack: &[u8], cache: &Path) -> Option<PathBuf> {
    if pack.is_empty() {
        return None;
    }
    let hash = pack.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    let dir = cache.join(format!("runtime-libs-{hash:016x}"));
    if !dir.join(".done").is_file() {
        std::fs::create_dir_all(&dir).ok()?;
        for (name, data) in unpack(pack) {
            std::fs::write(dir.join(&name), data).ok()?;
        }
        std::fs::write(dir.join(".done"), "").ok()?;
    }
    Some(dir)
}

/// A folder with links to the bundled libraries in `all` that `has` says the system lacks; None: it lacks none.
fn missing_dir(all: &Path, names: &[String], has: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut miss: Vec<&String> = names.iter().filter(|n| !has(n)).collect();
    if miss.is_empty() {
        return None;
    }
    miss.sort();
    let key = miss.iter().fold(0xcbf29ce484222325u64, |h, n| n.bytes().fold(h, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)));
    let dir = all.join(format!("use-{key:016x}"));
    std::fs::create_dir_all(&dir).ok()?;
    for n in miss {
        let link = dir.join(n);
        if !link.exists() {
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(all.join(n), &link);
        }
    }
    Some(dir)
}

/// `LD_LIBRARY_PATH` for 1C: the bundled libraries the system lacks first, then what was set. None: nothing to add.
pub fn runtime_env() -> Option<(String, String)> {
    if !cfg!(target_os = "linux") || std::env::var_os("ONEC_NO_RUNTIME_LIBS").is_some() {
        return None;
    }
    let all = extract(PACK, &crate::cache_dir())?;
    let dir = missing_dir(&all, &bundled(), system_has)?;
    let old = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
    let value = if old.is_empty() { dir.display().to_string() } else { format!("{}:{old}", dir.display()) };
    Some(("LD_LIBRARY_PATH".into(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut p = vec![];
        for (n, d) in files {
            p.extend((n.len() as u16).to_le_bytes());
            p.extend(n.as_bytes());
            p.extend((d.len() as u64).to_le_bytes());
            p.extend(*d);
        }
        p
    }

    // Unix file names (no .exe) and Linux libraries: Windows has its own code path
    #[cfg(unix)]
    #[test]
    fn only_what_the_system_lacks() {
        let tmp = tempfile::tempdir().unwrap();
        let p = pack(&[("LICENSE-woff2", b"MIT"), ("libwoff2dec.so.1.0.2", b"elf1"), ("libbrotlidec.so.1", b"elf2")]);
        assert_eq!(unpack(&p).len(), 3);
        let all = extract(&p, tmp.path()).unwrap();
        assert_eq!(std::fs::read(all.join("libwoff2dec.so.1.0.2")).unwrap(), b"elf1");
        assert_eq!(extract(&p, tmp.path()).unwrap(), all, "once per content");
        let names = vec!["libbrotlidec.so.1".to_string(), "libwoff2dec.so.1.0.2".to_string()];
        let dir = missing_dir(&all, &names, |n| n.starts_with("libbrotli")).unwrap();
        let got: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(got, ["libwoff2dec.so.1.0.2"]);
        assert_eq!(std::fs::read(dir.join("libwoff2dec.so.1.0.2")).unwrap(), b"elf1");
        assert!(missing_dir(&all, &names, |_| true).is_none());
        assert!(extract(&[], tmp.path()).is_none());
    }
}
