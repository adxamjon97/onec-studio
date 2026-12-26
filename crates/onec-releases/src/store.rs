//! JSON storage in one folder (`$ONEC_LOADER_HOME`, else `data/releases` in 1Studio's folder, [`onec_core::paths`];
//! the files of 1C_Loader are copied there once on the first start):
//!
//! * `settings.json`  — login name (never the password), download folder, request pause,
//!   extra search folders, nick aliases for configuration templates.
//! * `catalog.json`   — the last product, release and file lists read from the site.
//! * `downloads.json` — files fetched by 1C_Loader.
//!
//! Each file is written whole to a temporary name of its own and renamed, so a crash never leaves half a file;
//! changes go through `update_*` under a file lock ([`onec_core::fsutil`]), so the window and the CLI never
//! wipe out each other's changes.

use crate::model::{Downloaded, FileEntry, Product, Release};
use onec_core::fsutil;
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

/// The part of 1Studio's folder the releases keep their files in.
pub const PART: &str = "releases";

/// Portable mode: a marker (`1studio.portable`, or 1C_Loader's) or a `data/` folder next to the program.
pub fn portable() -> bool {
    onec_core::paths::portable()
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// `$ONEC_LOADER_HOME`, else `<1studio folder>/data/releases` (portable mode included).
    pub fn open_default() -> io::Result<Store> {
        let dir = crate::env("HOME").map(PathBuf::from).unwrap_or_else(|| onec_core::paths::data_dir(PART));
        Store::open(&dir)
    }

    /// Turns portable mode on: creates the marker and `<exe dir>/data/1studio/data/releases`, copying this
    /// store's JSON files there when they are not there yet. Returns the new data folder.
    pub fn make_portable(&self) -> io::Result<PathBuf> {
        let exe_dir = onec_core::paths::exe_dir().ok_or_else(|| io::Error::other("папка программы не найдена"))?;
        self.make_portable_in(&exe_dir)
    }

    /// [`Store::make_portable`] next to the program `exe_dir`.
    pub fn make_portable_in(&self, exe_dir: &Path) -> io::Result<PathBuf> {
        let data = onec_core::paths::data_in(&onec_core::paths::portable_root(exe_dir), PART);
        fs::create_dir_all(&data)?;
        fs::write(exe_dir.join(onec_core::paths::PORTABLE_MARKER), "1studio: данные — в папке data рядом с программой\n")?;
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
        fsutil::read_json(&self.dir.join(name))
    }

    fn write<T: Serialize>(&self, name: &str, v: &T) -> io::Result<()> {
        fsutil::write_json_locked(&self.dir.join(name), v)
    }

    /// Reads the file under the lock, lets `f` change it, writes it back; returns what is now saved.
    fn update<T, E>(&self, name: &str, f: impl FnOnce(&mut T) -> Result<(), E>) -> io::Result<Result<T, E>>
    where
        T: Serialize + DeserializeOwned + Default,
    {
        fsutil::update_json_locked(&self.dir.join(name), f)
    }

    pub fn settings(&self) -> Settings {
        self.read("settings.json")
    }

    /// Replaces the whole file: what another process saved in between is lost — change settings
    /// with [`Store::update_settings`].
    pub fn save_settings(&self, s: &Settings) -> io::Result<()> {
        self.write("settings.json", s)
    }

    /// Changes the saved settings: `f` gets what is in the file now (under the lock), so changes another
    /// process made meanwhile stay. Returns the saved settings; `f`'s refusal saves nothing.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings) -> Result<(), String>) -> Result<Settings, String> {
        self.update("settings.json", f).map_err(|e| e.to_string())?
    }

    pub fn catalog(&self) -> Catalog {
        self.read("catalog.json")
    }

    pub fn save_catalog(&self, c: &Catalog) -> io::Result<()> {
        self.write("catalog.json", c)
    }

    /// Changes the cached catalog under the lock; returns the saved catalog.
    pub fn update_catalog(&self, f: impl FnOnce(&mut Catalog)) -> io::Result<Catalog> {
        self.update("catalog.json", |c| {
            f(c);
            Ok::<_, io::Error>(())
        })?
    }

    /// Changes the download records under the lock.
    pub fn update_downloads(&self, f: impl FnOnce(&mut Vec<Downloaded>)) -> io::Result<Vec<Downloaded>> {
        self.update("downloads.json", |all| {
            f(all);
            Ok::<_, io::Error>(())
        })?
    }

    pub fn downloads(&self) -> Vec<Downloaded> {
        self.read("downloads.json")
    }

    /// Records a finished download, replacing an older record of the same file.
    pub fn add_download(&self, d: Downloaded) -> io::Result<()> {
        self.update_downloads(|all| {
            all.retain(|x| !(x.nick == d.nick && x.version == d.version && x.path == d.path));
            all.push(d);
        })
        .map(drop)
    }

    pub fn replace_downloads(&self, all: &[Downloaded]) -> io::Result<()> {
        self.write("downloads.json", &all)
    }

    /// Drops records whose file is gone from disk; returns how many.
    pub fn prune_downloads(&self) -> io::Result<usize> {
        let mut gone = 0;
        self.update_downloads(|all| {
            let before = all.len();
            all.retain(|d| Path::new(&d.file).is_file());
            gone = before - all.len();
        })?;
        Ok(gone)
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
    fn portable_copies_the_files_next_to_the_program() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(&tmp.path().join("home")).unwrap();
        store.save_settings(&Settings { login: "me".into(), ..Default::default() }).unwrap();
        let exe = tmp.path().join("prog");
        fs::create_dir(&exe).unwrap();
        let dir = store.make_portable_in(&exe).unwrap();
        assert_eq!(dir, exe.join("data/1studio/data/releases"));
        assert!(exe.join("1studio.portable").is_file() && onec_core::paths::portable_in(&exe));
        assert_eq!(Store::open(&dir).unwrap().settings().login, "me");
        assert!(store.dir().join("settings.json").is_file(), "the old files stay");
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
