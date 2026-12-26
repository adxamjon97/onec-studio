//! One folder for everything 1Studio keeps: every crate asks [`root`], [`data_dir`] or [`cache_dir`].
//!
//! | what                                  | where (in the folder)    |
//! |---------------------------------------|--------------------------|
//! | window settings                       | `settings.json`          |
//! | settings of «Read infobase»           | `reader/settings.txt`    |
//! | releases: login, catalog, downloads   | `data/releases/`         |
//! | learned speeds of the converter       | `data/convert/speed.json`|
//! | cache: inspections, 1C start logs, unpacked sources, tools (BSL LS) | `cache/` |
//!
//! The folder itself:
//!
//! * `STUDIO_CONFIG` (a folder) — tests and screenshots, so the real files stay as they are (nothing is carried over);
//! * portable mode — `1studio.portable` (or an old marker) or a `data` folder next to the program: `<program>/data/1studio`;
//! * otherwise the system's config folder: `~/.config/1studio` (Linux), `%APPDATA%\1studio` (Windows),
//!   `~/Library/Application Support/1studio` (macOS).
//!
//! The apps 1Studio was merged from kept their files elsewhere (see [`old_places`]). The first start copies them in,
//! once: through a `.part` folder renamed when complete, with a marker in `.carried-over/`; the old files are never
//! moved, changed or deleted.

use std::path::{Path, PathBuf};

pub const DIR_NAME: &str = "1studio";
pub const PORTABLE_MARKER: &str = "1studio.portable";
/// Markers of the apps before the merge and the rename; each still turns portable mode on.
pub const OLD_PORTABLE_MARKERS: [&str; 3] = ["1C_Studio.portable", "1C_Loader.portable", "1C_get.portable"];
/// The folder of 1Studio before 0.17.0 (1C Studio).
pub const OLD_DIR_NAME: &str = "1C_Studio";
/// Overrides the folder (tests, screenshots).
pub const ENV: &str = "STUDIO_CONFIG";
/// Where the markers of done carry-overs are kept, inside the folder.
pub const CARRIED: &str = ".carried-over";

/// The places of the system (and of the old apps) the folder is found from; [`System::current`] reads them,
/// tests build their own for any OS.
#[derive(Clone, Debug, Default)]
pub struct System {
    pub windows: bool,
    /// The folder of the running program (portable mode).
    pub exe_dir: Option<PathBuf>,
    /// `dirs::config_dir()`: `~/.config`, `%APPDATA%`, `~/Library/Application Support`.
    pub config: Option<PathBuf>,
    /// `dirs::data_dir()`: `~/.local/share`, `%APPDATA%`, `~/Library/Application Support` (1C_Loader).
    pub data: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub xdg_config: Option<PathBuf>,
    pub xdg_cache: Option<PathBuf>,
    pub appdata: Option<PathBuf>,
    pub local_appdata: Option<PathBuf>,
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl System {
    pub fn current() -> System {
        System {
            windows: cfg!(windows),
            exe_dir: exe_dir(),
            config: dirs::config_dir(),
            data: dirs::data_dir(),
            home: dirs::home_dir().or_else(|| var("HOME")),
            xdg_config: var("XDG_CONFIG_HOME"),
            xdg_cache: var("XDG_CACHE_HOME"),
            appdata: var("APPDATA"),
            local_appdata: var("LOCALAPPDATA"),
        }
    }

    fn portable_exe(&self) -> Option<&Path> {
        self.exe_dir.as_deref().filter(|d| portable_in(d))
    }
}

pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// Portable mode next to the program `exe_dir`: a marker or a `data` folder.
pub fn portable_in(exe_dir: &Path) -> bool {
    exe_dir.join(PORTABLE_MARKER).is_file()
        || OLD_PORTABLE_MARKERS.iter().any(|m| exe_dir.join(m).is_file())
        || exe_dir.join("data").is_dir()
}

pub fn portable() -> bool {
    exe_dir().is_some_and(|d| portable_in(&d))
}

/// The folder in portable mode: `<program>/data/1studio`.
pub fn portable_root(exe_dir: &Path) -> PathBuf {
    exe_dir.join("data").join(DIR_NAME)
}

/// The folder for these places of the system (without `STUDIO_CONFIG`).
pub fn root_in(sys: &System) -> PathBuf {
    match sys.portable_exe() {
        Some(d) => portable_root(d),
        None => sys.config.clone().unwrap_or_else(std::env::temp_dir).join(DIR_NAME),
    }
}

/// `<folder>/data/<part>`: kept data of one part (`releases`, `convert`).
pub fn data_in(root: &Path, part: &str) -> PathBuf {
    root.join("data").join(part)
}

/// `<folder>/cache`: what can be made again.
pub fn cache_in(root: &Path) -> PathBuf {
    root.join("cache")
}

/// The folder of 1Studio's own files (see the module); the first call carries the old places over.
pub fn root() -> PathBuf {
    if let Some(d) = var(ENV) {
        return d;
    }
    let sys = System::current();
    let root = root_in(&sys);
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let places = old_places(&root, &sys);
        let mut done: Vec<&str> = vec![];
        for p in &places {
            if done.contains(&p.what) {
                continue;
            }
            done.push(p.what);
            let same: Vec<OldPlace> = places.iter().filter(|o| o.what == p.what).cloned().collect();
            if let Err(e) = carry_once(&root, &same) {
                eprintln!("1studio: the files of {} were not carried over: {e}", p.what);
            }
        }
    });
    root
}

pub fn data_dir(part: &str) -> PathBuf {
    data_in(&root(), part)
}

pub fn cache_dir() -> PathBuf {
    cache_in(&root())
}

/// A place an older app kept its files, and where they go now.
#[derive(Clone, Debug, PartialEq)]
pub struct OldPlace {
    /// The name of the marker; places with the same name are tried in order, the first found is copied.
    pub what: &'static str,
    pub from: PathBuf,
    pub to: PathBuf,
    /// Only these names of the folder (None: all of it).
    pub only: Option<&'static [&'static str]>,
}

const LOADER_FILES: &[&str] = &["settings.json", "catalog.json", "downloads.json", "auth.json"];
/// From the cache of 1C_Launcher only what cannot be made again: start logs and downloaded tools (BSL LS);
/// inspections, unpacked libraries and lists are rebuilt.
const LAUNCHER_CACHE: &[&str] = &["starts", "tools"];
const READER_FILES: &[&str] = &["settings.txt"];
const CONVERTER_FILES: &[&str] = &["speed.json"];

/// Where the older apps kept their files, for this system and folder `root`. In portable mode only the places
/// next to the program: the settings of the computer's user stay theirs.
pub fn old_places(root: &Path, sys: &System) -> Vec<OldPlace> {
    let mut v = vec![];
    let mut add = |what, from: Option<PathBuf>, to: PathBuf, only| {
        if let Some(from) = from {
            v.push(OldPlace { what, from, to, only });
        }
    };
    if let Some(exe) = sys.portable_exe() {
        add("1C_Studio", Some(exe.join("data").join(OLD_DIR_NAME)), root.to_path_buf(), None);
        add("1C_Loader", Some(exe.join("data")), data_in(root, "releases"), Some(LOADER_FILES));
        return v;
    }
    let config = sys.config.clone();
    add("1C_Studio", config.map(|c| c.join(OLD_DIR_NAME)), root.to_path_buf(), None);
    for name in ["1C_Loader", "1C_get"] {
        add("1C_Loader", sys.data.as_ref().map(|d| d.join(name)), data_in(root, "releases"), None);
    }
    // 1C_Launcher: `$XDG_CACHE_HOME/onec-mod`, else `~/.cache/onec-mod`; its checker also looked in %LOCALAPPDATA%
    let caches = [sys.xdg_cache.clone(), sys.home.as_ref().map(|h| h.join(".cache")), sys.local_appdata.clone()];
    for c in caches {
        add("1C_Launcher", c.map(|c| c.join("onec-mod")), cache_in(root), Some(LAUNCHER_CACHE));
    }
    // 1C_Reader and 1C_Converter: %APPDATA%, else `$XDG_CONFIG_HOME`, else `~/.config` (macOS too)
    let old_config = if sys.windows {
        sys.appdata.clone()
    } else {
        sys.xdg_config.clone().or_else(|| sys.home.as_ref().map(|h| h.join(".config")))
    };
    add("1C_Reader", old_config.as_ref().map(|c| c.join("1C_Reader")), root.join("reader"), Some(READER_FILES));
    add("1C_Converter", old_config.map(|c| c.join("1C_Converter")), data_in(root, "convert"), Some(CONVERTER_FILES));
    v
}

/// Carries over the first of `places` (all of one `what`) that has something to copy, unless the marker
/// `.carried-over/<what>` says this was done. The marker is written once every place was looked at without
/// an error, copied or not, so it runs once. True when copied.
/// Runs under a file lock next to the marker, so the window and the CLI started at once never copy into the
/// same `.part` folder.
pub fn carry_once(root: &Path, places: &[OldPlace]) -> std::io::Result<bool> {
    let Some(what) = places.first().map(|p| p.what) else { return Ok(false) };
    let marker = root.join(CARRIED).join(what);
    if marker.exists() {
        return Ok(false);
    }
    crate::fsutil::locked(&marker, || carry_unlocked(root, places, &marker))?
}

fn carry_unlocked(root: &Path, places: &[OldPlace], marker: &Path) -> std::io::Result<bool> {
    if marker.exists() {
        return Ok(false);
    }
    let mut from = None;
    for p in places {
        if carry_over(&p.from, &p.to, p.only)? {
            from = Some(p.from.display().to_string());
            break;
        }
    }
    std::fs::create_dir_all(marker.parent().unwrap_or(root))?;
    std::fs::write(marker, format!("{}\n", from.as_deref().unwrap_or("-")))?;
    Ok(from.is_some())
}

/// Copies the folder `old` (or only the names `only` of it) to `new` when `new` does not exist yet: into
/// `<new>.part` first, renamed when complete, so a stopped copy never looks finished. The old folder stays as it
/// was, as a backup. True when copied.
pub fn carry_over(old: &Path, new: &Path, only: Option<&[&str]>) -> std::io::Result<bool> {
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    let names: Vec<std::ffi::OsString> = match only {
        Some(only) => only.iter().map(Into::into).filter(|n: &std::ffi::OsString| old.join(n).exists()).collect(),
        None => std::fs::read_dir(old)?.map(|e| e.map(|e| e.file_name())).collect::<Result<_, _>>()?,
    };
    if only.is_some() && names.is_empty() {
        return Ok(false);
    }
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        if from.is_dir() {
            std::fs::create_dir_all(to)?;
            for e in std::fs::read_dir(from)? {
                let e = e?;
                copy(&e.path(), &to.join(e.file_name()))?;
            }
            Ok(())
        } else {
            std::fs::copy(from, to).map(drop)
        }
    }
    let mut part = new.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)?;
    for n in names {
        copy(&old.join(&n), &part.join(&n))?;
    }
    std::fs::rename(&part, new)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    fn linux() -> System {
        System {
            windows: false,
            exe_dir: Some(p("/opt/1studio")),
            config: Some(p("/home/u/.config")),
            data: Some(p("/home/u/.local/share")),
            home: Some(p("/home/u")),
            ..Default::default()
        }
    }

    fn windows() -> System {
        let roaming = p(r"C:\Users\u\AppData\Roaming");
        System {
            windows: true,
            exe_dir: Some(p(r"C:\Program Files\1studio")),
            config: Some(roaming.clone()),
            data: Some(roaming.clone()),
            home: Some(p(r"C:\Users\u")),
            appdata: Some(roaming),
            local_appdata: Some(p(r"C:\Users\u\AppData\Local")),
            ..Default::default()
        }
    }

    fn macos() -> System {
        let support = p("/Users/u/Library/Application Support");
        System {
            windows: false,
            exe_dir: Some(p("/Applications/1studio.app/Contents/MacOS")),
            config: Some(support.clone()),
            data: Some(support),
            home: Some(p("/Users/u")),
            ..Default::default()
        }
    }

    fn place<'a>(v: &'a [OldPlace], what: &str) -> Vec<&'a OldPlace> {
        v.iter().filter(|o| o.what == what).collect()
    }

    #[test]
    fn the_folder_on_each_system() {
        assert_eq!(root_in(&linux()), p("/home/u/.config/1studio"));
        assert_eq!(root_in(&windows()), p(r"C:\Users\u\AppData\Roaming").join("1studio"));
        assert_eq!(root_in(&macos()), p("/Users/u/Library/Application Support/1studio"));
        let r = root_in(&linux());
        assert_eq!(data_in(&r, "releases"), p("/home/u/.config/1studio/data/releases"));
        assert_eq!(data_in(&r, "convert"), p("/home/u/.config/1studio/data/convert"));
        assert_eq!(cache_in(&r), p("/home/u/.config/1studio/cache"));
    }

    #[test]
    fn old_places_on_linux() {
        let s = System { xdg_cache: Some(p("/x/cache")), ..linux() };
        let r = root_in(&s);
        let v = old_places(&r, &s);
        assert_eq!(place(&v, "1C_Studio")[0].from, p("/home/u/.config/1C_Studio"));
        assert_eq!(place(&v, "1C_Studio")[0].to, r);
        let loader = place(&v, "1C_Loader");
        assert_eq!((loader[0].from.clone(), loader[1].from.clone()), (p("/home/u/.local/share/1C_Loader"), p("/home/u/.local/share/1C_get")));
        assert_eq!(loader[0].to, r.join("data/releases"));
        let cache = place(&v, "1C_Launcher");
        assert_eq!((cache[0].from.clone(), cache[1].from.clone()), (p("/x/cache/onec-mod"), p("/home/u/.cache/onec-mod")));
        assert_eq!(cache[0].to, r.join("cache"));
        assert_eq!(place(&v, "1C_Reader")[0].from, p("/home/u/.config/1C_Reader"));
        assert_eq!(place(&v, "1C_Reader")[0].to, r.join("reader"));
        assert_eq!(place(&v, "1C_Converter")[0].from, p("/home/u/.config/1C_Converter"));
        assert_eq!(place(&v, "1C_Converter")[0].to, r.join("data/convert"));
        // $XDG_CONFIG_HOME was where 1C_Reader and 1C_Converter looked first
        let s = System { xdg_config: Some(p("/x/conf")), ..linux() };
        assert_eq!(place(&old_places(&r, &s), "1C_Reader")[0].from, p("/x/conf/1C_Reader"));
    }

    #[test]
    fn old_places_on_windows_and_macos() {
        let s = windows();
        let r = root_in(&s);
        let v = old_places(&r, &s);
        let roaming = p(r"C:\Users\u\AppData\Roaming");
        assert_eq!(place(&v, "1C_Studio")[0].from, roaming.join("1C_Studio"));
        assert_eq!(place(&v, "1C_Loader")[0].from, roaming.join("1C_Loader"));
        assert_eq!(place(&v, "1C_Reader")[0].from, roaming.join("1C_Reader"));
        assert_eq!(place(&v, "1C_Converter")[0].from, roaming.join("1C_Converter"));
        let cache: Vec<_> = place(&v, "1C_Launcher").iter().map(|o| o.from.clone()).collect();
        assert!(cache.contains(&p(r"C:\Users\u\AppData\Local").join("onec-mod")), "{cache:?}");

        let s = macos();
        let r = root_in(&s);
        let v = old_places(&r, &s);
        let support = p("/Users/u/Library/Application Support");
        assert_eq!(place(&v, "1C_Studio")[0].from, support.join("1C_Studio"));
        assert_eq!(place(&v, "1C_Loader")[0].from, support.join("1C_Loader"));
        assert_eq!(place(&v, "1C_Reader")[0].from, p("/Users/u/.config/1C_Reader"));
        assert_eq!(place(&v, "1C_Launcher")[0].from, p("/Users/u/.cache/onec-mod"));
    }

    #[test]
    fn portable_mode_keeps_everything_next_to_the_program() {
        let d = tempfile::tempdir().unwrap();
        let s = System { exe_dir: Some(d.path().to_path_buf()), ..linux() };
        assert_eq!(root_in(&s), p("/home/u/.config/1studio"), "no marker, no data folder: not portable");
        for marker in [PORTABLE_MARKER, "1C_Loader.portable"] {
            std::fs::write(d.path().join(marker), "").unwrap();
            assert!(portable_in(d.path()));
            let r = root_in(&s);
            assert_eq!(r, d.path().join("data").join("1studio"));
            assert_eq!(data_in(&r, "releases"), d.path().join("data/1studio/data/releases"));
            assert_eq!(cache_in(&r), d.path().join("data/1studio/cache"));
            // only the old places next to the program, not the user's folders
            let v = old_places(&r, &s);
            assert!(v.iter().all(|o| o.from.starts_with(d.path())), "{v:?}");
            assert_eq!(place(&v, "1C_Loader")[0].from, d.path().join("data"));
            std::fs::remove_file(d.path().join(marker)).unwrap();
        }
        std::fs::create_dir(d.path().join("data")).unwrap();
        assert_eq!(root_in(&s), d.path().join("data").join("1studio"), "a data folder alone turns it on");
    }

    #[test]
    fn carried_over_once_and_the_old_files_stay() {
        let d = tempfile::tempdir().unwrap();
        let (old, root) = (d.path().join("old/1C_Loader"), d.path().join("new/1studio"));
        std::fs::create_dir_all(old.join("sub")).unwrap();
        std::fs::write(old.join("settings.json"), r#"{"login":"me"}"#).unwrap();
        std::fs::write(old.join("sub/x.txt"), "x").unwrap();
        let before = std::fs::metadata(old.join("settings.json")).unwrap().modified().unwrap();
        let pl = OldPlace { what: "1C_Loader", from: old.clone(), to: data_in(&root, "releases"), only: None };
        assert!(carry_once(&root, std::slice::from_ref(&pl)).unwrap());
        assert_eq!(std::fs::read_to_string(root.join("data/releases/settings.json")).unwrap(), r#"{"login":"me"}"#);
        assert!(root.join("data/releases/sub/x.txt").is_file());
        assert!(!root.join("data/releases.part").exists());
        assert!(root.join(CARRIED).join("1C_Loader").is_file());
        // the old folder is untouched
        assert_eq!(std::fs::read_to_string(old.join("settings.json")).unwrap(), r#"{"login":"me"}"#);
        assert_eq!(std::fs::metadata(old.join("settings.json")).unwrap().modified().unwrap(), before);
        assert!(old.join("sub/x.txt").is_file());
        // once: the old one changes, or the new one is removed by the user, nothing is copied again
        std::fs::write(old.join("settings.json"), r#"{"login":"other"}"#).unwrap();
        assert!(!carry_once(&root, std::slice::from_ref(&pl)).unwrap());
        std::fs::remove_dir_all(root.join("data/releases")).unwrap();
        assert!(!carry_once(&root, std::slice::from_ref(&pl)).unwrap());
        assert!(!root.join("data/releases").exists());
    }

    #[test]
    fn only_the_named_files_and_nothing_found() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("1studio");
        let data = d.path().join("data");
        std::fs::create_dir_all(data.join("1studio")).unwrap();
        std::fs::write(data.join("catalog.json"), "{}").unwrap();
        std::fs::write(data.join("other.bin"), "x").unwrap();
        let pl = OldPlace { what: "1C_Loader", from: data.clone(), to: data_in(&root, "releases"), only: Some(LOADER_FILES) };
        assert!(carry_once(&root, std::slice::from_ref(&pl)).unwrap());
        let names: Vec<_> = std::fs::read_dir(root.join("data/releases")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("catalog.json")]);
        assert!(data.join("other.bin").is_file() && data.join("catalog.json").is_file());
        // no old folder: nothing copied, marked as done
        let none = OldPlace { what: "1C_Reader", from: d.path().join("none"), to: root.join("reader"), only: Some(READER_FILES) };
        assert!(!carry_once(&root, std::slice::from_ref(&none)).unwrap());
        assert!(!root.join("reader").exists() && root.join(CARRIED).join("1C_Reader").is_file());
        // a folder without the named files: nothing copied
        let empty = d.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        let pl = OldPlace { what: "1C_Converter", from: empty, to: data_in(&root, "convert"), only: Some(CONVERTER_FILES) };
        assert!(!carry_once(&root, std::slice::from_ref(&pl)).unwrap());
        assert!(!root.join("data/convert").exists());
    }

    #[test]
    fn the_first_old_place_found_is_copied() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("1studio");
        let to = data_in(&root, "releases");
        let (a, b) = (d.path().join("1C_Loader"), d.path().join("1C_get"));
        std::fs::create_dir(&b).unwrap();
        std::fs::write(b.join("settings.json"), "old").unwrap();
        let places = [
            OldPlace { what: "1C_Loader", from: a, to: to.clone(), only: None },
            OldPlace { what: "1C_Loader", from: b.clone(), to: to.clone(), only: None },
        ];
        assert!(carry_once(&root, &places).unwrap());
        assert_eq!(std::fs::read_to_string(to.join("settings.json")).unwrap(), "old");
        assert!(b.join("settings.json").is_file(), "never moved");
        assert!(std::fs::read_to_string(root.join(CARRIED).join("1C_Loader")).unwrap().contains("1C_get"));
        assert!(!carry_once(&root, &places).unwrap());
    }

    /// An existing folder (1Studio 0.17 users): the old 1C Studio folder is not copied over it.
    #[test]
    fn an_existing_folder_is_never_overwritten() {
        let d = tempfile::tempdir().unwrap();
        let (old, root) = (d.path().join("1C_Studio"), d.path().join("1studio"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(old.join("settings.json"), "old").unwrap();
        std::fs::write(root.join("settings.json"), "new").unwrap();
        let pl = OldPlace { what: "1C_Studio", from: old, to: root.clone(), only: None };
        assert!(!carry_once(&root, &[pl]).unwrap());
        assert_eq!(std::fs::read_to_string(root.join("settings.json")).unwrap(), "new");
        assert!(!d.path().join("1studio.part").exists());
    }
}
