//! Files that several 1studio processes (the window, the CLI, the reader) change at the same time.
//!
//! * [`write_atomic`] — the whole new text goes to a temporary file with a name of its own (process id and a
//!   counter), then replaces the file in one step: a crash never leaves half a file, and two writers never
//!   share a temporary file.
//! * [`locked`] — an exclusive advisory lock on `.<name>.lock` next to the file, held while `f` runs. The data
//!   file itself is never locked, so readers and the rename are never blocked (Windows locks are mandatory).
//! * [`update_json_locked`] — read, change and write a JSON file under that lock, so a change of one process
//!   never wipes out a change another process made in between.

use serde::{Serialize, de::DeserializeOwned};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn sibling(path: &Path, prefix: &str, suffix: &str) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{prefix}{name}{suffix}"))
}

/// Writes `bytes` to `path` through a temporary file of this process and write, then renames it over `path`
/// (which replaces an existing file on Windows too). Creates the parent folder.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = sibling(path, ".", &format!(".{}-{n}.tmp", std::process::id()));
    let res = fs::write(&tmp, bytes).and_then(|()| fs::rename(&tmp, path));
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Runs `f` holding an exclusive lock on `.<name>.lock` next to `path`; waits while another process
/// (or another thread with its own lock) holds it. The lock goes away with the file handle, even on a crash.
pub fn locked<R>(path: &Path, f: impl FnOnce() -> R) -> io::Result<R> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let lock: File = OpenOptions::new().create(true).truncate(false).write(true).open(sibling(path, ".", ".lock"))?;
    lock.lock()?;
    let r = f();
    drop(lock);
    Ok(r)
}

/// Reads `path` as JSON (missing or broken — `T::default()`), lets `f` change it and writes it back with
/// [`write_atomic`], all under [`locked`]. When `f` refuses (`Err`), nothing is written.
/// Returns the value now in the file; the outer error is a file error, the inner one is `f`'s.
pub fn update_json_locked<T, E>(path: &Path, f: impl FnOnce(&mut T) -> Result<(), E>) -> io::Result<Result<T, E>>
where
    T: Serialize + DeserializeOwned + Default,
{
    locked(path, || -> io::Result<Result<T, E>> {
        let mut v: T = read_json(path);
        if let Err(e) = f(&mut v) {
            return Ok(Err(e));
        }
        write_atomic(path, &serde_json::to_vec_pretty(&v)?)?;
        Ok(Ok(v))
    })?
}

/// Writes `v` as JSON under [`locked`] with [`write_atomic`] (a whole replacement, no read).
pub fn write_json_locked<T: Serialize>(path: &Path, v: &T) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(v)?;
    locked(path, || write_atomic(path, &bytes))?
}

/// `path` as JSON; missing or broken — `T::default()`.
pub fn read_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn threads_with_their_own_locks_lose_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sub/settings.json");
        std::thread::scope(|s| {
            for t in 0..4 {
                let path = &path;
                s.spawn(move || {
                    for i in 0..100 {
                        update_json_locked(path, |m: &mut BTreeMap<String, u32>| {
                            m.insert(format!("{t}-{i}"), i);
                            Ok::<_, ()>(())
                        })
                        .unwrap()
                        .unwrap();
                    }
                });
            }
        });
        let m: BTreeMap<String, u32> = read_json(&path);
        assert_eq!(m.len(), 400);
        let left: Vec<_> = fs::read_dir(tmp.path().join("sub")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert!(left.iter().all(|n| !n.to_string_lossy().ends_with(".tmp")), "no temporary files left: {left:?}");
    }

    #[test]
    fn a_refused_change_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.json");
        fs::write(&path, "{not json").unwrap();
        let r = update_json_locked(&path, |_: &mut BTreeMap<String, u32>| Err("no")).unwrap();
        assert_eq!(r, Err("no"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "{not json");
        write_json_locked(&path, &BTreeMap::from([("a", 1)])).unwrap();
        assert_eq!(read_json::<BTreeMap<String, u32>>(&path)["a"], 1);
        write_atomic(&path, b"{}").unwrap();
        assert!(read_json::<BTreeMap<String, u32>>(&path).is_empty());
    }
}
