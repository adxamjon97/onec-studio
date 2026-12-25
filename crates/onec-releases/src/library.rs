//! Libraries: storage folders for downloaded releases, like Steam's. Each holds
//! `<path>/<nick>/<version>/<files>`. One is the default — new downloads go there
//! (`Settings::download_dir` mirrors its path). A release moves between libraries whole:
//! renamed when both are on one disk, otherwise copied file by file (resumable: a file already
//! copied with the right size is kept), checked by size, and only then deleted at the source;
//! `downloads.json` follows the move.

use crate::model::Downloaded;
use crate::store::{Library, Settings, Store};
use serde::Serialize;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const MAIN: &str = "Основная";

/// The libraries, never empty: with none configured, one at `download_dir`.
pub fn list(s: &Settings) -> Vec<Library> {
    if s.libraries.is_empty() {
        vec![Library { name: MAIN.into(), path: s.download_dir.clone() }]
    } else {
        s.libraries.clone()
    }
}

pub fn default(s: &Settings) -> Library {
    let all = list(s);
    all.iter().find(|l| l.name == s.default_library).cloned().unwrap_or_else(|| all[0].clone())
}

pub fn find(s: &Settings, name: &str) -> Result<Library, String> {
    list(s).into_iter().find(|l| l.name == name).ok_or_else(|| format!("нет библиотеки «{name}»"))
}

fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p.trim_end_matches(['/', '\\'])));
    norm(a) == norm(b)
}

pub fn add(s: &mut Settings, name: &str, path: &str) -> Result<(), String> {
    let (name, path) = (name.trim(), path.trim());
    if name.is_empty() || path.is_empty() {
        return Err("нужны имя и папка".into());
    }
    let mut all = list(s);
    if all.iter().any(|l| l.name == name) {
        return Err(format!("библиотека «{name}» уже есть"));
    }
    if all.iter().any(|l| same_path(&l.path, path)) {
        return Err(format!("папка уже в списке: {path}"));
    }
    fs::create_dir_all(path).map_err(|e| format!("не удалось создать папку {path}: {e}"))?;
    if s.default_library.is_empty() {
        s.default_library = all[0].name.clone();
    }
    all.push(Library { name: name.into(), path: path.into() });
    s.libraries = all;
    Ok(())
}

/// Takes a library off the list; its files stay on disk. The default one cannot be removed.
pub fn remove(s: &mut Settings, name: &str) -> Result<(), String> {
    let lib = find(s, name)?;
    if default(s).name == lib.name {
        return Err("это библиотека по умолчанию — сначала назначьте другую".into());
    }
    s.libraries = list(s).into_iter().filter(|l| l.name != name).collect();
    Ok(())
}

pub fn set_default(s: &mut Settings, name: &str) -> Result<(), String> {
    let lib = find(s, name)?;
    s.libraries = list(s);
    s.default_library = lib.name;
    s.download_dir = lib.path;
    Ok(())
}

/// Changes the default library's folder (the «папка загрузок» field).
pub fn set_default_path(s: &mut Settings, path: &str) {
    let def = default(s).name;
    if !s.libraries.is_empty() {
        for l in &mut s.libraries {
            if l.name == def {
                l.path = path.into();
            }
        }
    }
    s.download_dir = path.into();
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LibRelease {
    pub nick: String,
    pub version: String,
    pub path: String,
    pub size: u64,
    pub files: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LibraryInfo {
    pub name: String,
    pub path: String,
    pub default: bool,
    pub exists: bool,
    /// Bytes of the disk the library is on; 0 when unknown.
    pub total: u64,
    pub free: u64,
    /// Bytes taken by its releases.
    pub used: u64,
    pub releases: Vec<LibRelease>,
}

fn dirs_in(p: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().to_str()?.to_string(), e.path())))
        .filter(|(n, _)| !n.starts_with('.'))
        .collect();
    v.sort();
    v
}

fn files_under(p: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in fs::read_dir(p).into_iter().flatten().flatten() {
        let path = e.path();
        if path.is_dir() {
            out.extend(files_under(&path));
        } else if path.is_file() {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Each library with disk space and the releases in it.
pub fn info(s: &Settings) -> Vec<LibraryInfo> {
    let def = default(s).name;
    list(s)
        .into_iter()
        .map(|l| {
            let root = PathBuf::from(&l.path);
            let releases: Vec<LibRelease> = dirs_in(&root)
                .into_iter()
                .flat_map(|(nick, ndir)| {
                    dirs_in(&ndir).into_iter().map(move |(version, vdir)| {
                        let files = files_under(&vdir);
                        let size = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
                        LibRelease { nick: nick.clone(), version, path: vdir.display().to_string(), size, files: files.len() }
                    })
                })
                .filter(|r| r.files > 0)
                .collect();
            let exists = root.is_dir();
            LibraryInfo {
                default: l.name == def,
                exists,
                total: if exists { fs2::total_space(&root).unwrap_or(0) } else { 0 },
                free: if exists { fs2::available_space(&root).unwrap_or(0) } else { 0 },
                used: releases.iter().map(|r| r.size).sum(),
                releases,
                name: l.name,
                path: l.path,
            }
        })
        .collect()
}

/// Progress of a move: bytes done, bytes total, current file name.
pub type MoveProgress<'a> = &'a mut dyn FnMut(u64, u64, &str);

fn rel_dir(lib: &Library, nick: &str, version: &str) -> PathBuf {
    Path::new(&lib.path).join(nick).join(version)
}

/// Moves `<from>/<nick>/<version>` to the library `to`. Returns the new folder.
#[allow(clippy::too_many_arguments)] // public API used by the app and CLI; a struct would only rename the list
pub fn move_release(store: &Store, s: &Settings, nick: &str, version: &str, from: &str, to: &str, progress: MoveProgress, cancel: &AtomicBool) -> Result<PathBuf, String> {
    let (from, to) = (find(s, from)?, find(s, to)?);
    if same_path(&from.path, &to.path) {
        return Err("это одна и та же папка".into());
    }
    let src = rel_dir(&from, nick, version);
    let dst = rel_dir(&to, nick, version);
    if !src.is_dir() {
        return Err(format!("нет папки {}", src.display()));
    }
    let files = files_under(&src);
    let total: u64 = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;

    // Same disk and nothing there yet: one rename.
    if !dst.exists() && fs::rename(&src, &dst).is_ok() {
        progress(total, total, "");
    } else {
        let mut done = 0u64;
        let mut buf = vec![0u8; 1 << 20];
        for f in &files {
            let rel = f.strip_prefix(&src).unwrap();
            let target = dst.join(rel);
            let len = f.metadata().map_err(|e| e.to_string())?.len();
            let name = rel.display().to_string();
            if target.metadata().is_ok_and(|m| m.len() == len) {
                done += len;
                progress(done, total, &name);
                continue;
            }
            fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
            let tmp = target.with_file_name(format!("{}.moving", target.file_name().unwrap().to_string_lossy()));
            let mut r = fs::File::open(f).map_err(|e| format!("{}: {e}", f.display()))?;
            let mut w = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(w);
                    let _ = fs::remove_file(&tmp);
                    return Err("Отменено: исходные файлы на месте, перенос можно продолжить".into());
                }
                let n = r.read(&mut buf).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                w.write_all(&buf[..n]).map_err(|e| format!("запись {}: {e}", tmp.display()))?;
                done += n as u64;
                progress(done, total, &name);
            }
            w.sync_all().map_err(|e| e.to_string())?;
            drop(w);
            let got = tmp.metadata().map_err(|e| e.to_string())?.len();
            if got != len {
                let _ = fs::remove_file(&tmp);
                return Err(format!("размер не совпал: {name} ({got} из {len})"));
            }
            fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
        }
        // Everything is there with the right sizes: only now the source goes.
        for f in &files {
            let target = dst.join(f.strip_prefix(&src).unwrap());
            let ok = target.metadata().ok().map(|m| m.len()) == f.metadata().ok().map(|m| m.len());
            if !ok {
                return Err(format!("проверка не прошла: {}", target.display()));
            }
        }
        fs::remove_dir_all(&src).map_err(|e| format!("скопировано, но не удалось удалить источник: {e}"))?;
    }
    if let Some(parent) = src.parent() {
        let _ = fs::remove_dir(parent); // only if empty
    }
    repoint(store, &src, &dst).map_err(|e| e.to_string())?;
    Ok(dst)
}

/// Downloads under `from` now live under `to`.
fn repoint(store: &Store, from: &Path, to: &Path) -> std::io::Result<()> {
    let mut all: Vec<Downloaded> = store.downloads();
    for d in &mut all {
        if let Ok(rest) = Path::new(&d.file).strip_prefix(from) {
            d.file = to.join(rest).display().to_string();
        }
    }
    store.replace_downloads(&all)
}

/// Deletes a release folder from a library and its download records.
pub fn delete_release(store: &Store, s: &Settings, lib: &str, nick: &str, version: &str) -> Result<(), String> {
    let lib = find(s, lib)?;
    let dir = rel_dir(&lib, nick, version);
    if !dir.starts_with(&lib.path) || nick.contains(['/', '\\']) || version.contains(['/', '\\']) || nick.starts_with('.') || version.starts_with('.') {
        return Err("недопустимый путь".into());
    }
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = dir.parent() {
        let _ = fs::remove_dir(parent);
    }
    let all: Vec<Downloaded> = store.downloads().into_iter().filter(|d| !Path::new(&d.file).starts_with(&dir)).collect();
    store.replace_downloads(&all).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Store, Settings) {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("home")).unwrap();
        let mut s = Settings { download_dir: tmp.path().join("a").display().to_string(), ..Default::default() };
        add(&mut s, "Б", &tmp.path().join("b").display().to_string()).unwrap();
        let rel = tmp.path().join("a/Platform83/8.3.25.1394");
        fs::create_dir_all(rel.join("sub")).unwrap();
        fs::write(rel.join("deb64.zip"), vec![7u8; 3_000_000]).unwrap();
        fs::write(rel.join("sub/readme.txt"), "x").unwrap();
        store
            .add_download(Downloaded { nick: "Platform83".into(), version: "8.3.25.1394".into(), path: "p".into(), file: rel.join("deb64.zip").display().to_string(), size: 3_000_000, at: String::new() })
            .unwrap();
        (tmp, store, s)
    }

    #[test]
    fn list_add_default_remove() {
        let (tmp, _store, mut s) = setup();
        assert_eq!(list(&s).len(), 2);
        assert_eq!(default(&s).name, MAIN);
        assert!(add(&mut s, "В", &tmp.path().join("a").display().to_string()).is_err(), "same folder twice");
        assert!(remove(&mut s, MAIN).is_err(), "default stays");
        set_default(&mut s, "Б").unwrap();
        assert_eq!(s.download_dir, tmp.path().join("b").display().to_string());
        remove(&mut s, MAIN).unwrap();
        assert_eq!(list(&s).len(), 1);
        set_default_path(&mut s, "/x");
        assert_eq!((list(&s)[0].path.as_str(), s.download_dir.as_str()), ("/x", "/x"));
    }

    #[test]
    fn info_counts_releases() {
        let (_tmp, _store, s) = setup();
        let i = info(&s);
        assert_eq!(i[0].releases.len(), 1);
        assert_eq!((i[0].releases[0].files, i[0].releases[0].size), (2, 3_000_001));
        assert!(i[0].default && i[0].total > 0 && i[0].free > 0);
        assert!(i[1].releases.is_empty());
    }

    #[test]
    fn copy_move_resumes_and_updates_downloads() {
        let (tmp, store, s) = setup();
        // A half-done earlier attempt: one file already there with the right size.
        let dst = tmp.path().join("b").join("Platform83").join("8.3.25.1394");
        fs::create_dir_all(dst.join("sub")).unwrap();
        fs::write(dst.join("sub/readme.txt"), "x").unwrap();
        let mut last = (0, 0);
        let to = move_release(&store, &s, "Platform83", "8.3.25.1394", MAIN, "Б", &mut |d, t, _| last = (d, t), &AtomicBool::new(false)).unwrap();
        assert_eq!(to, dst);
        assert_eq!(last, (3_000_001, 3_000_001));
        assert_eq!(fs::metadata(dst.join("deb64.zip")).unwrap().len(), 3_000_000);
        assert!(!tmp.path().join("a/Platform83").exists(), "source and its empty nick folder are gone");
        assert_eq!(store.downloads()[0].file, dst.join("deb64.zip").display().to_string());
        // And back, by rename this time (nothing at the target).
        move_release(&store, &s, "Platform83", "8.3.25.1394", "Б", MAIN, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap();
        assert!(tmp.path().join("a/Platform83/8.3.25.1394/deb64.zip").is_file());
    }

    #[test]
    fn cancelled_move_keeps_source() {
        let (tmp, store, s) = setup();
        fs::create_dir_all(tmp.path().join("b/Platform83/8.3.25.1394")).unwrap(); // forces the copy path
        let err = move_release(&store, &s, "Platform83", "8.3.25.1394", MAIN, "Б", &mut |_, _, _| {}, &AtomicBool::new(true)).unwrap_err();
        assert!(err.contains("Отменено"));
        assert!(tmp.path().join("a/Platform83/8.3.25.1394/deb64.zip").is_file());
        assert!(!tmp.path().join("b/Platform83/8.3.25.1394/deb64.zip.moving").exists());
    }

    #[test]
    fn delete_release_and_records() {
        let (tmp, store, s) = setup();
        assert!(delete_release(&store, &s, MAIN, "..", "x").is_err());
        delete_release(&store, &s, MAIN, "Platform83", "8.3.25.1394").unwrap();
        assert!(!tmp.path().join("a/Platform83").exists());
        assert!(store.downloads().is_empty());
    }
}
