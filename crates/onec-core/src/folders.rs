//! Files and folders 1C itself uses: its text files (UTF-16LE or UTF-8), `1cestart.cfg` with the
//! templates location, the templates folder, and the list of folders worth opening
//! (templates, base list, user settings and cache, EDT, the newest platform). From 1C_Loader.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

/// Reads a 1C text file: UTF-16LE with a BOM, or UTF-8 with or without one.
pub fn read_1c_text(p: &Path) -> Option<String> {
    let b = fs::read(p).ok()?;
    if let Some(rest) = b.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&units));
    }
    Some(String::from_utf8_lossy(b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b)).into_owned())
}

/// `1cestart.cfg`, where 1C keeps `ConfigurationTemplatesLocation`.
pub fn cestart_cfg() -> PathBuf {
    if cfg!(windows) {
        dirs::config_dir().unwrap_or_default().join(r"1C\1CEStart\1cestart.cfg")
    } else {
        home().join(".1C/1cestart/1cestart.cfg")
    }
}

/// `ConfigurationTemplatesLocation` from a `1cestart.cfg`.
pub fn templates_from_cfg(cfg: &Path) -> Option<PathBuf> {
    read_1c_text(cfg)?
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("ConfigurationTemplatesLocation"))
        .map(|(_, v)| PathBuf::from(v.trim()))
        .filter(|p| !p.as_os_str().is_empty())
}

/// 1C's default templates folder (`tmplts`).
pub fn default_templates() -> PathBuf {
    if cfg!(windows) {
        dirs::config_dir().unwrap_or_default().join(r"1C\1cv8\tmplts")
    } else {
        home().join(".1cv8/1C/1cv8/tmplts")
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Folder {
    pub title: String,
    pub path: String,
    pub exists: bool,
}

/// Folders 1C and the Configurator use. `standard`: also the user settings and cache folders.
pub fn onec_folders(templates: &Path, ibases: Option<&Path>, standard: bool, edt: Option<&Path>, platform: Option<&Path>) -> Vec<Folder> {
    let mut v: Vec<(&str, PathBuf)> = vec![("Шаблоны конфигураций (tmplts)", templates.to_path_buf())];
    if let Some(p) = ibases.and_then(Path::parent) {
        v.push(("Список баз и настройки запуска (1cestart)", p.to_path_buf()));
    }
    if standard {
        if cfg!(windows) {
            v.push(("Настройки пользователя 1С", dirs::config_dir().unwrap_or_default().join(r"1C\1cv8")));
            v.push(("Кэш 1С", dirs::data_local_dir().unwrap_or_default().join(r"1C\1cv8")));
        } else {
            v.push(("Настройки и кэш 1С", home().join(".1cv8/1C/1cv8")));
        }
    }
    if let Some(b) = edt.and_then(Path::parent) {
        v.push(("1C:EDT (программа)", b.to_path_buf()));
    }
    if let Some(b) = platform.and_then(Path::parent) {
        v.push(("Платформа 1С (новейшая)", b.to_path_buf()));
    }
    v.into_iter().map(|(t, p)| Folder { title: t.into(), exists: p.is_dir(), path: p.display().to_string() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // new; the same reading is also tested through onec-releases (install.rs)
    #[test]
    fn templates_location_from_1cestart_cfg() {
        let t = tempfile::tempdir().unwrap();
        let cfg = t.path().join("1cestart.cfg");
        let text = "DefaultVersion=8.3\r\nConfigurationTemplatesLocation=/srv/tmplts\r\n";
        let mut b = vec![0xFF, 0xFE];
        b.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        fs::write(&cfg, b).unwrap();
        assert_eq!(templates_from_cfg(&cfg), Some(PathBuf::from("/srv/tmplts")));
        fs::write(&cfg, "\u{feff}DefaultVersion=8.3\n").unwrap();
        assert_eq!(templates_from_cfg(&cfg), None);
        assert_eq!(read_1c_text(&t.path().join("none")), None);
    }

    #[test]
    fn folder_list() {
        let t = tempfile::tempdir().unwrap();
        let f = onec_folders(t.path(), Some(&t.path().join("1cestart/ibases.v8i")), false, None, Some(&t.path().join("8.5/1cv8")));
        assert_eq!(f.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Шаблоны конфигураций (tmplts)", "Список баз и настройки запуска (1cestart)", "Платформа 1С (новейшая)"]);
        assert!(f[0].exists && !f[1].exists);
    }
}
