//! A cache of the module list and the method index of a base, in a folder the caller gives (1Studio passes its
//! cache folder). A cache file belongs to one base file and one table: it is used only while the base has the
//! same path, size and time of change, so a changed base is read again. Bases of sources are not cached.
//!
//! The folder does not grow without end. The name of a cache file comes from the base path and the table, so a
//! newer state of the same base overwrites its older file in place. Each write then sweeps the folder
//! ([`sweep`]): it removes the files of bases that are no longer there, files not used for [`MAX_AGE`] (a file
//! read from the cache counts as used), half-written files left by a stopped program after an hour, and then the
//! least recently used files until the folder is under [`MAX_BYTES`]. The file just written is never removed.
use crate::db::Db;
use crate::modules::{Method, Module};
use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Cache files not used for this long are removed.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// The folder is kept under this size: the least recently used files go first.
pub const MAX_BYTES: u64 = 256 << 20;
/// A half-written file (`*.tmp<pid>`) older than this belongs to a program that stopped.
const TMP_AGE: Duration = Duration::from_secs(3600);

const LIST: &str = "1studio-modules 1";
const METHODS: &str = "1studio-methods 1";

/// What says the base is the same: its full path, size and time of change (ns since 1970).
fn stamp(db: &Db) -> Option<(PathBuf, u64, u128)> {
    if db.is_sources() {
        return None;
    }
    let path = std::fs::canonicalize(&db.path).unwrap_or_else(|_| db.path.clone());
    let m = std::fs::metadata(&path).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((path, m.len(), t))
}

/// FNV-1a: stable between builds (the name of a cache file must not change with the compiler).
fn fnv(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in p.iter().chain(&[0u8]) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// The cache file of the base and table, and its first line.
fn place(db: &Db, table: &str, dir: &Path, kind: &str, ext: &str) -> Option<(PathBuf, String)> {
    let (path, size, time) = stamp(db)?;
    let p = path.to_string_lossy();
    let file = dir.join(format!("{:016x}.{ext}", fnv(&[p.as_bytes(), table.as_bytes()])));
    Some((file, format!("{kind}\t{size}\t{time}\t{table}\t{}", esc(&p))))
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            c => o.push(c),
        }
    }
    o
}

fn unesc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        match it.next() {
            Some('t') => o.push('\t'),
            Some('n') => o.push('\n'),
            Some('r') => o.push('\r'),
            Some(c) => o.push(c),
            None => {}
        }
    }
    o
}

/// A fingerprint of a module list: the method index is kept for that list only.
fn list_print(mods: &[Module]) -> String {
    let mut parts: Vec<&[u8]> = Vec::with_capacity(mods.len() * 2);
    for m in mods {
        parts.push(m.file.as_bytes());
        parts.push(m.entry.as_bytes());
    }
    format!("{}:{:016x}", mods.len(), fnv(&parts))
}

/// Reads the lines after the header, or None when the file is not there or belongs to another state of the base.
fn read(file: &Path, header: &str) -> Option<String> {
    let s = std::fs::read_to_string(file).ok()?;
    let (first, rest) = s.split_once('\n')?;
    if first != header {
        return None;
    }
    // a file read counts as used: the sweep keeps it (best effort, the time is only a hint)
    if let Ok(f) = std::fs::OpenOptions::new().append(true).open(file) {
        let _ = f.set_modified(SystemTime::now());
    }
    Some(rest.to_string())
}

/// Writes the cache file whole (a file being written is never read half-done).
fn write(file: &Path, header: &str, body: &str) -> Result<()> {
    let dir = file.parent().ok_or_else(|| anyhow!("нет папки кэша"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = file.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, format!("{header}\n{body}"))?;
    std::fs::rename(&tmp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    sweep(dir, file, SystemTime::now(), MAX_AGE, MAX_BYTES);
    Ok(())
}

/// The base path a cache file belongs to: the last field of the header for a list, the one before the
/// fingerprint for methods. None when the file is not a cache file of ours.
fn base_of(file: &Path) -> Option<PathBuf> {
    use std::io::BufRead;
    let mut first = String::new();
    std::io::BufReader::new(std::fs::File::open(file).ok()?).read_line(&mut first).ok()?;
    let f: Vec<&str> = first.trim_end_matches('\n').split('\t').collect();
    match f.first().copied() {
        Some(LIST) if f.len() == 5 => Some(PathBuf::from(unesc(f[4]))),
        Some(METHODS) if f.len() == 6 => Some(PathBuf::from(unesc(f[4]))),
        _ => None,
    }
}

/// Cleans the cache folder (see the module doc): files of bases that are gone, files not used for `max_age`,
/// stale half-written files, then the oldest files while the folder is over `max_bytes`. `keep` stays.
/// Errors are ignored: a file that cannot be removed is simply left.
pub fn sweep(dir: &Path, keep: &Path, now: SystemTime, max_age: Duration, max_bytes: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut left: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() || path == keep {
            continue;
        }
        let ext = path.extension().and_then(|x| x.to_str()).unwrap_or("");
        let age = now.duration_since(m.modified().unwrap_or(now)).unwrap_or_default();
        let gone = if ext.starts_with("tmp") {
            age > TMP_AGE
        } else if ext == "modules" || ext == "methods" {
            age > max_age || base_of(&path).is_none_or(|b| !b.exists())
        } else {
            // not ours: left alone
            continue;
        };
        if gone {
            let _ = std::fs::remove_file(&path);
        } else if !ext.starts_with("tmp") {
            left.push((m.modified().unwrap_or(now), m.len(), path));
        }
    }
    let keep_len = std::fs::metadata(keep).map(|m| m.len()).unwrap_or(0);
    let mut total: u64 = keep_len + left.iter().map(|x| x.1).sum::<u64>();
    left.sort();
    for (_, len, path) in left {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

/// The module list of `table` kept for this very base file (see [`crate::modules::list`]).
pub fn load_list(db: &Db, table: &str, dir: &Path) -> Option<Vec<Module>> {
    let (file, header) = place(db, table, dir, LIST, "modules")?;
    let body = read(&file, &header)?;
    let mut out = Vec::new();
    for l in body.lines() {
        let f: Vec<String> = l.split('\t').map(unesc).collect();
        let [class, object, kind, file, entry, owner] = <[String; 6]>::try_from(f).ok()?;
        out.push(Module { class, object, kind, file, entry, owner });
    }
    Some(out)
}

/// Keeps the module list of `table` for this base file.
pub fn save_list(db: &Db, table: &str, dir: &Path, mods: &[Module]) -> Result<()> {
    let Some((file, header)) = place(db, table, dir, LIST, "modules") else {
        return Ok(());
    };
    let mut body = String::new();
    for m in mods {
        let f = [&m.class, &m.object, &m.kind, &m.file, &m.entry, &m.owner];
        body.push_str(&f.map(|x| esc(x)).join("\t"));
        body.push('\n');
    }
    write(&file, &header, &body)
}

/// The method index kept for this base file and this very module list (see [`crate::modules::method_index`]).
pub fn load_methods(db: &Db, table: &str, dir: &Path, mods: &[Module]) -> Option<Vec<Method>> {
    let (file, header) = place(db, table, dir, METHODS, "methods")?;
    let body = read(&file, &format!("{header}\t{}", list_print(mods)))?;
    let mut out = Vec::new();
    for l in body.lines() {
        let mut f = l.splitn(4, '\t');
        let module: usize = f.next()?.parse().ok()?;
        let line: usize = f.next()?.parse().ok()?;
        let export = f.next()? == "1";
        let name = unesc(f.next()?);
        if module >= mods.len() {
            return None;
        }
        out.push(Method { module, name, line, export });
    }
    Some(out)
}

/// Keeps the method index of `mods` for this base file.
pub fn save_methods(db: &Db, table: &str, dir: &Path, mods: &[Module], methods: &[Method]) -> Result<()> {
    let Some((file, header)) = place(db, table, dir, METHODS, "methods") else {
        return Ok(());
    };
    let mut body = String::new();
    for m in methods {
        body.push_str(&format!("{}\t{}\t{}\t{}\n", m.module, m.line, u8::from(m.export), esc(&m.name)));
    }
    write(&file, &format!("{header}\t{}", list_print(mods)), &body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escapes_round_trip() {
        for s in ["", "a\tb", "c\\d\ne\r", "\\t", "Справочники"] {
            assert_eq!(unesc(&esc(s)), s);
        }
    }
}
