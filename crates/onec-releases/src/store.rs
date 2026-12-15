//! JSON storage in one folder (`$ONEC_LOADER_HOME`, else the OS data folder `.../1C_Loader`):
//!
//! * `settings.json`  — login name (never the password), download folder, request pause,
//!   extra search folders, nick aliases for configuration templates.
//! * `catalog.json`   — the last product, release and file lists read from the site.
//! * `downloads.json` — files fetched by 1C_Loader.
//!
//! Each file is written whole to a temporary name and renamed, so a crash never leaves half a file.

use crate::model::{Downloaded, FileEntry, Product, Release};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A storage folder for downloaded releases: `<path>/<nick>/<version>/<files>`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub name: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub login: String,
    pub site: String,
    pub download_dir: String,
    /// Pause between requests to the site, milliseconds.
    pub interval_ms: u64,
    /// Extra folders to search, besides the standard ones.
    pub platform_roots: Vec<String>,
    pub edt_roots: Vec<String>,
    pub template_roots: Vec<String>,
    /// Search the standard install folders too (off only for tests and special setups).
    pub standard_roots: bool,
    /// The 1C configuration templates folder (`tmplts`); empty — as 1C itself says
    /// (`ConfigurationTemplatesLocation` in 1cestart.cfg), else the platform default.
    pub templates_dir: String,
    /// Storage folders for downloaded releases, like Steam libraries. Empty — one library at
    /// `download_dir`. `download_dir` always mirrors the default library's path.
    pub libraries: Vec<Library>,
    /// Name of the library new downloads go to.
    pub default_library: String,
    /// The 1C infobase list (`ibases.v8i`); empty — the standard place.
    pub ibases_path: String,
    /// 1C:EDT workspaces added by hand.
    pub edt_workspaces: Vec<String>,
    /// Found EDT workspaces the user removed from the list.
    pub hidden_workspaces: Vec<String>,
    /// Site nick → template folder name, when they differ (e.g. "Trade110": "Trade").
    pub aliases: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            login: String::new(),
            site: crate::site::DEFAULT_BASE.into(),
            download_dir: dirs::download_dir()
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Downloads"))
                .join("1C_Loader")
                .display()
                .to_string(),
            interval_ms: 1000,
            platform_roots: vec![],
            edt_roots: vec![],
            template_roots: vec![],
            standard_roots: true,
            templates_dir: String::new(),
            libraries: vec![],
            default_library: String::new(),
            ibases_path: String::new(),
            edt_workspaces: vec![],
            hidden_workspaces: vec![],
            aliases: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalog {
    pub updated: String,
    pub products: Vec<Product>,
    pub releases: BTreeMap<String, Cached<Vec<Release>>>,
    /// Key: `nick@version`.
    pub files: BTreeMap<String, Cached<Vec<FileEntry>>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cached<T> {
    pub updated: String,
    pub items: T,
}

pub fn files_key(nick: &str, version: &str) -> String {
    format!("{nick}@{version}")
}

pub const PORTABLE_MARKER: &str = "1C_Loader.portable";
/// The marker before the rename; still turns portable mode on.
pub const OLD_PORTABLE_MARKER: &str = "1C_get.portable";

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn portable_dir() -> Option<PathBuf> {
    exe_dir().map(|d| d.join("data"))
}

/// Portable mode: `1C_Loader.portable` or a `data/` folder next to the executable.
pub fn portable() -> bool {
    exe_dir().is_some_and(|d| d.join(PORTABLE_MARKER).is_file() || d.join(OLD_PORTABLE_MARKER).is_file() || d.join("data").is_dir())
}

/// `<data>/1C_Loader`; an old `<data>/1C_get` (from before the rename) is moved there once.
pub fn migrate_data_dir(data: &Path) -> PathBuf {
    let (new, old) = (data.join("1C_Loader"), data.join("1C_get"));
    if !new.exists() && old.is_dir() && fs::rename(&old, &new).is_err() {
        return old; // another disk or no rights: keep using the old folder
    }
    new
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// `$ONEC_LOADER_HOME`, else `<exe dir>/data` in portable mode, else the OS data folder.
    pub fn open_default() -> io::Result<Store> {
        let dir = crate::env("HOME")
            .map(PathBuf::from)
            .or_else(|| portable_dir().filter(|_| portable()))
            .or_else(|| dirs::data_dir().map(|d| migrate_data_dir(&d)))
            .ok_or_else(|| io::Error::other("no data folder"))?;
        Store::open(&dir)
    }

    /// Turns portable mode on: creates the marker and `<exe dir>/data`, copying this store's
    /// JSON files there when they are not there yet. Returns the new data folder.
    pub fn make_portable(&self) -> io::Result<PathBuf> {
        let exe_dir = exe_dir().ok_or_else(|| io::Error::other("папка программы не найдена"))?;
        let data = exe_dir.join("data");
        fs::create_dir_all(&data)?;
        fs::write(exe_dir.join(PORTABLE_MARKER), "1C_Loader: данные — в папке data рядом с программой\n")?;
        if data != self.dir {
            for name in ["settings.json", "catalog.json", "downloads.json", crate::secret::AUTH_FILE] {
                let (from, to) = (self.dir.join(name), data.join(name));
                if from.is_file() && !to.exists() {
                    fs::copy(&from, &to)?;
                }
            }
        }
        Ok(data)
    }

    pub fn open(dir: &Path) -> io::Result<Store> {
        fs::create_dir_all(dir)?;
        Ok(Store { dir: dir.to_path_buf() })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        fs::read(self.dir.join(name))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn write<T: Serialize>(&self, name: &str, v: &T) -> io::Result<()> {
        let tmp = self.dir.join(format!(".{name}.tmp"));
        fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
        fs::rename(tmp, self.dir.join(name))
    }

    pub fn settings(&self) -> Settings {
        self.read("settings.json")
    }

    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        self.write("settings.json", s)
    }

    pub fn catalog(&self) -> Catalog {
        self.read("catalog.json")
    }

    pub fn save_catalog(&self, c: &Catalog) -> io::Result<()> {
        self.write("catalog.json", c)
    }

    pub fn downloads(&self) -> Vec<Downloaded> {
        self.read("downloads.json")
    }

    /// Records a finished download, replacing an older record of the same file.
    pub fn add_download(&self, d: Downloaded) -> io::Result<()> {
        let mut all = self.downloads();
        all.retain(|x| !(x.nick == d.nick && x.version == d.version && x.path == d.path));
        all.push(d);
        self.write("downloads.json", &all)
    }

    pub fn replace_downloads(&self, all: &[Downloaded]) -> io::Result<()> {
        self.write("downloads.json", &all)
    }

    /// Drops records whose file is gone from disk; returns how many.
    pub fn prune_downloads(&self) -> io::Result<usize> {
        let mut all = self.downloads();
        let before = all.len();
        all.retain(|d| Path::new(&d.file).is_file());
        self.write("downloads.json", &all)?;
        Ok(before - all.len())
    }
}

/// Current UTC time as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    stamp(secs)
}

fn stamp(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_data_dir_is_moved_once() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("1C_get");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("settings.json"), r#"{"login":"me"}"#).unwrap();
        let dir = migrate_data_dir(tmp.path());
        assert_eq!(dir, tmp.path().join("1C_Loader"));
        assert!(!old.exists() && dir.join("settings.json").is_file());
        assert_eq!(Store::open(&dir).unwrap().settings().login, "me");
        // Both present (old came back): the new one wins, the old is left alone.
        fs::create_dir(&old).unwrap();
        assert_eq!(migrate_data_dir(tmp.path()), dir);
        assert!(old.is_dir());
        // Fresh machine: just the new name.
        let fresh = tempfile::tempdir().unwrap();
        assert_eq!(migrate_data_dir(fresh.path()), fresh.path().join("1C_Loader"));
    }

    #[test]
    fn stamps() {
        assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(stamp(1_796_728_186), "2026-12-08T11:09:46Z");
    }

    #[test]
    fn round_trip_and_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::open(tmp.path()).unwrap();
        assert_eq!(s.settings().interval_ms, 1000);
        let mut set = s.settings();
        set.login = "me".into();
        s.save_settings(&set).unwrap();
        assert_eq!(s.settings().login, "me");
        let text = fs::read_to_string(tmp.path().join("settings.json")).unwrap();
        assert!(!text.to_lowercase().contains("password"));

        let file = tmp.path().join("a.zip");
        fs::write(&file, "x").unwrap();
        let d = |p: &str, f: &Path| Downloaded { nick: "N".into(), version: "1".into(), path: p.into(), file: f.display().to_string(), size: 1, at: now() };
        s.add_download(d("p", &file)).unwrap();
        s.add_download(d("p", &file)).unwrap();
        s.add_download(d("q", &tmp.path().join("gone"))).unwrap();
        assert_eq!(s.downloads().len(), 2);
        assert_eq!(s.prune_downloads().unwrap(), 1);
        assert_eq!(s.downloads().len(), 1);
    }

    #[test]
    fn broken_json_reads_as_default() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("catalog.json"), "{not json").unwrap();
        let s = Store::open(tmp.path()).unwrap();
        assert_eq!(s.catalog(), Catalog::default());
    }
}
