//! Installed 1C:EDT: folders whose name holds "edt" and a version (`1c-edt-2026.2.2+21-x86_64`,
//! `1C_EDT 2024.2`), under the 1C:EDT Start installations folder and the component folder.
//! One module for 1C_Loader (what is installed), 1C_Launcher/onec-runner (`1cedtcli`, `1cedt`).

use crate::version;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static EDT_VER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d{4}\.\d+(?:\.\d+)?(?:[+_]\d+)?)").unwrap());

#[derive(Clone, Debug, PartialEq)]
pub struct Edt {
    /// "2026.2.2.21" (the build after `+` becomes the fourth part), "2024.2" for EDT Start lines.
    pub version: String,
    pub dir: PathBuf,
}

impl Edt {
    /// A program of this installation (`1cedt`, `1cedtcli`), if present.
    pub fn program(&self, name: &str) -> Option<PathBuf> {
        let p = self.dir.join(crate::exe_name(name));
        p.is_file().then_some(p)
    }

    pub fn version_parts(&self) -> Vec<u64> {
        version::parts(&self.version)
    }
}

/// 1C:EDT Start's installations and the 1C components folder.
pub fn default_edt_roots() -> Vec<PathBuf> {
    if cfg!(windows) {
        let local = dirs::data_local_dir().unwrap_or_default();
        vec![local.join(r"1C\1cedtstart\installations"), r"C:\Program Files\1C\1CE\components".into()]
    } else {
        let home = dirs::home_dir().unwrap_or_default();
        vec![home.join(".local/share/1C/1cedtstart/installations"), "/opt/1C/1CE/components".into()]
    }
}

pub(crate) fn subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.file_name().to_str()?.to_string(), e.path())))
        .collect();
    v.sort();
    v
}

/// The version in an EDT folder name; `None` for other folders (EDT Start itself, Ruby…).
pub fn edt_version(dir_name: &str) -> Option<String> {
    if !dir_name.to_lowercase().contains("edt") {
        return None;
    }
    Some(EDT_VER.captures(dir_name)?.get(1)?.as_str().replace(['+', '_'], "."))
}

/// Every EDT under `roots`, in folder name order per root.
pub fn find_edts(roots: &[PathBuf]) -> Vec<Edt> {
    roots
        .iter()
        .flat_map(|r| subdirs(r))
        .filter_map(|(name, dir)| Some(Edt { version: edt_version(&name)?, dir }))
        .collect()
}

/// The newest EDT that has `program` (`1cedt`, `1cedtcli`).
pub fn newest_edt_program(roots: &[PathBuf], program: &str) -> Option<PathBuf> {
    let mut v = find_edts(roots);
    v.sort_by(|a, b| version::cmp(&b.version, &a.version));
    v.iter().find_map(|e| e.program(program))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    // from 1C_Loader (local.rs) and 1C_Launcher (onec-runner)
    #[test]
    fn finds_edt_folders() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        fs::create_dir_all(r.join("1C_EDT 2024.2")).unwrap();
        fs::create_dir_all(r.join("1c-edt-2024.1.5+4-x86_64")).unwrap();
        fs::create_dir_all(r.join("1c-enterprise-ruby-1.0")).unwrap();
        fs::create_dir_all(r.join("1c-edt-start-0.10.0+448-x86_64")).unwrap();
        let e: Vec<String> = find_edts(&[r.to_path_buf(), r.join("none")]).into_iter().map(|i| i.version).collect();
        assert_eq!(e, ["2024.2", "2024.1.5.4"]);
        assert_eq!(edt_version("1c-edt-2026.2.2+21-x86_64").as_deref(), Some("2026.2.2.21"));
        let newest = r.join("1c-edt-2026.2.2+21-x86_64");
        fs::create_dir_all(&newest).unwrap();
        fs::write(newest.join(crate::exe_name("1cedt")), "").unwrap();
        fs::write(r.join("1c-edt-2024.1.5+4-x86_64").join(crate::exe_name("1cedt")), "").unwrap();
        assert_eq!(newest_edt_program(&[r.to_path_buf()], "1cedt"), Some(newest.join(crate::exe_name("1cedt"))));
        assert_eq!(newest_edt_program(&[r.to_path_buf()], "1cedtcli"), None);
    }
}
