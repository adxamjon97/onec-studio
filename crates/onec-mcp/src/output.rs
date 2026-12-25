//! Where tools that write may write: only to a path the caller named, never over something that is there.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

/// An absolute path that does not exist yet, in a folder that does: a new file (or folder) the tool creates.
pub fn new_file(out: &str) -> Result<PathBuf> {
    let p = absolute(out)?;
    if p.exists() {
        bail!("{} already exists: give a new file name", p.display());
    }
    parent_exists(&p)?;
    Ok(p)
}

/// An absolute path of a folder to write into: missing (it is created) or empty.
pub fn new_dir(out: &str) -> Result<PathBuf> {
    let p = absolute(out)?;
    if p.is_file() {
        bail!("{} is a file: give a new or empty folder", p.display());
    }
    if p.is_dir() && std::fs::read_dir(&p)?.next().is_some() {
        bail!("{} is not empty: give a new or empty folder", p.display());
    }
    parent_exists(&p)?;
    Ok(p)
}

/// An existing absolute path to read.
pub fn existing(path: &str) -> Result<PathBuf> {
    let p = absolute(path)?;
    if !p.exists() {
        bail!("no such file or folder: {}", p.display());
    }
    Ok(p)
}

fn absolute(s: &str) -> Result<PathBuf> {
    let p = Path::new(s.trim());
    if s.trim().is_empty() || !p.is_absolute() {
        bail!("an absolute path is needed, got {s:?}");
    }
    Ok(p.to_path_buf())
}

fn parent_exists(p: &Path) -> Result<()> {
    match p.parent() {
        Some(d) if d.is_dir() => Ok(()),
        _ => bail!("the folder of {} does not exist", p.display()),
    }
}
