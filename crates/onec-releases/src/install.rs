//! «Установить»: a downloaded configuration release goes into the 1C templates folder
//! (`tmplts`), where 1C offers it when creating an infobase from a template and updating.
//! The distribution's `1cv8.efd` is unpacked directly (see [`crate::efd`]), whether it lies in
//! the release folder or inside a downloaded `.zip`. Platforms and 1C:EDT are not installed
//! here (that needs the system installer and admin rights): the user gets the command instead.

use crate::efd;
use crate::library;
use crate::model::Kind;
use crate::store::{Settings, Store};
use serde::Serialize;
use std::fs;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

// 1C's own files and folders live in onec-core (shared with the launcher).
pub use onec_core::{cestart_cfg, default_templates, read_1c_text, templates_from_cfg as from_cfg};

/// The templates folder: the setting, else what 1C itself uses (1cestart.cfg), else its default.
pub fn templates_dir(s: &Settings) -> PathBuf {
    if !s.templates_dir.trim().is_empty() {
        return PathBuf::from(s.templates_dir.trim());
    }
    from_cfg(&cestart_cfg()).unwrap_or_else(default_templates)
}

/// Where a downloaded release lies: a library folder, else the folder of a recorded download.
pub fn release_dir(store: &Store, s: &Settings, nick: &str, version: &str) -> Option<PathBuf> {
    library::info(s)
        .into_iter()
        .flat_map(|l| l.releases)
        .find(|r| r.nick == nick && r.version == version)
        .map(|r| PathBuf::from(r.path))
        .or_else(|| {
            store
                .downloads()
                .into_iter()
                .find(|d| d.nick == nick && d.version == version && Path::new(&d.file).is_file())
                .and_then(|d| Path::new(&d.file).parent().map(Path::to_path_buf))
        })
}

/// Where the template package is.
#[derive(Clone, Debug, PartialEq)]
pub enum Package {
    Efd(PathBuf),
    /// A ZIP and the entry name of `1cv8.efd` inside it.
    Zip(PathBuf, String),
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(files_in(&p));
        } else {
            v.push(p);
        }
    }
    v.sort();
    v
}

/// Finds `1cv8.efd` in a release folder (also inside `.zip` files). When there is none, the
/// error says which files are there and what to do.
pub fn find_package(dir: &Path) -> Result<Package, String> {
    let files = files_in(dir);
    if let Some(p) = files.iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("efd"))) {
        return Ok(Package::Efd(p.clone()));
    }
    for p in files.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))) {
        let Ok(mut z) = fs::File::open(p).map_err(|_| ()).and_then(|f| zip::ZipArchive::new(BufReader::new(f)).map_err(|_| ())) else {
            continue;
        };
        let entry = (0..z.len()).filter_map(|i| z.by_index(i).ok().and_then(|f| f.name().ok().map(|n| n.to_string()))).find(|n| n.to_lowercase().ends_with("1cv8.efd"));
        if let Some(name) = entry {
            return Ok(Package::Zip(p.clone(), name));
        }
    }
    let names: Vec<String> = files.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    let only_cfu = !names.is_empty() && names.iter().all(|n| n.to_lowercase().ends_with(".cfu") || n.to_lowercase().ends_with(".cf"));
    Err(if names.is_empty() {
        "в папке релиза нет файлов — сначала скачайте дистрибутив".into()
    } else if only_cfu {
        format!("здесь только файл обновления ({}) — его применяют в Конфигураторе («Обновить конфигурацию»); для шаблона скачайте полный дистрибутив (setup.zip)", names.join(", "))
    } else {
        format!("в файлах {} не найден 1cv8.efd; формат пока не поддерживается — распакуйте архив вручную, чтобы рядом лежал 1cv8.efd, и нажмите «Установить» снова", names.join(", "))
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Installed {
    pub templates: String,
    pub folders: Vec<String>,
    pub name: String,
    pub vendor: String,
    pub files: usize,
    pub size: u64,
}

fn unpack(pkg: &Package, root: &Path, progress: efd::Progress, cancel: &AtomicBool) -> io::Result<(efd::Header, Vec<PathBuf>)> {
    match pkg {
        Package::Efd(p) => efd::extract(BufReader::new(fs::File::open(p)?), root, progress, cancel),
        Package::Zip(p, name) => {
            let mut z = zip::ZipArchive::new(BufReader::new(fs::File::open(p)?)).map_err(io::Error::other)?;
            let entry = z.by_name(name).map_err(io::Error::other)?;
            efd::extract(BufReader::new(entry), root, progress, cancel)
        }
    }
}

/// Reads only the package header (what would be installed where).
pub fn peek(pkg: &Package) -> io::Result<efd::Header> {
    match pkg {
        Package::Efd(p) => efd::read_header(BufReader::new(fs::File::open(p)?)),
        Package::Zip(p, name) => {
            let mut z = zip::ZipArchive::new(BufReader::new(fs::File::open(p)?)).map_err(io::Error::other)?;
            let entry = z.by_name(name).map_err(io::Error::other)?;
            efd::read_header(BufReader::new(entry.take(u64::MAX)))
        }
    }
}

/// What to do instead for a platform or 1C:EDT release.
pub fn hint(kind: Kind, dir: &Path) -> String {
    let d = dir.display();
    match kind {
        Kind::Platform if cfg!(windows) => format!("Платформа ставится её установщиком: распакуйте архив из {d} и запустите setup.exe."),
        Kind::Platform => format!("Платформа ставится системным установщиком (нужны права администратора): распакуйте архив из {d} и выполните `sudo ./setup-full-*-x86_64.run` или `sudo dpkg -i *.deb`."),
        Kind::Edt if cfg!(windows) => format!("1C:EDT ставится через 1C:EDT Start: распакуйте архив из {d} и запустите 1ce-installer.exe."),
        Kind::Edt => format!("1C:EDT ставится через 1C:EDT Start: распакуйте архив из {d} (`tar xzf *.tar.gz`) и запустите `./1ce-installer`."),
        _ => format!("Файлы лежат в {d}."),
    }
}

/// Unpacks a downloaded configuration release into the templates folder (`into`, else
/// [`templates_dir`]).
#[allow(clippy::too_many_arguments)] // public API used by the app and CLI; a struct would only rename the list
pub fn install(store: &Store, s: &Settings, kind: Kind, nick: &str, version: &str, into: Option<&Path>, progress: efd::Progress, cancel: &AtomicBool) -> Result<Installed, String> {
    let dir = release_dir(store, s, nick, version).ok_or_else(|| format!("{nick} {version} не скачан — сначала скачайте дистрибутив"))?;
    if matches!(kind, Kind::Platform | Kind::Edt) {
        return Err(hint(kind, &dir));
    }
    let pkg = find_package(&dir)?;
    let root = into.map(Path::to_path_buf).unwrap_or_else(|| templates_dir(s));
    fs::create_dir_all(&root).map_err(|e| format!("каталог шаблонов {}: {e}", root.display()))?;
    let (h, files) = unpack(&pkg, &root, progress, cancel).map_err(|e| e.to_string())?;
    let (name, vendor) = h.title();
    Ok(Installed {
        templates: root.display().to_string(),
        folders: h.folders().iter().map(|f| root.join(f.replace('\\', "/")).display().to_string()).collect(),
        name,
        vendor,
        files: files.len(),
        size: h.total(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Downloaded;

    #[test]
    fn finds_efd_inside_zip() {
        // zip 9 (2.x had RUSTSEC-2026-0367…0548): names come back as Result now
        use std::io::Write;
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.zip");
        let mut w = zip::ZipWriter::new(fs::File::create(&p).unwrap());
        w.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"x").unwrap();
        w.start_file("Setup/1CV8.efd", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"efd").unwrap();
        w.finish().unwrap();
        match find_package(tmp.path()).unwrap() {
            Package::Zip(zp, name) => assert_eq!((zp, name.as_str()), (p, "Setup/1CV8.efd")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn templates_location_from_1cestart_cfg() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("1cestart.cfg");
        // 1C writes it as UTF-16LE with a BOM.
        let text = "DefaultVersion=8.3\r\nConfigurationTemplatesLocation=/home/u/.1cv8/tmplts\r\n";
        let mut b = vec![0xFF, 0xFE];
        b.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        fs::write(&cfg, b).unwrap();
        assert_eq!(from_cfg(&cfg), Some(PathBuf::from("/home/u/.1cv8/tmplts")));
        fs::write(&cfg, "\u{feff}ConfigurationTemplatesLocation=C:\\tmplts\n").unwrap();
        assert_eq!(from_cfg(&cfg), Some(PathBuf::from("C:\\tmplts")));
        let s = Settings { templates_dir: "/x/t".into(), ..Default::default() };
        assert_eq!(templates_dir(&s), PathBuf::from("/x/t"));
    }

    fn release(tmp: &Path, files: &[(&str, Vec<u8>)]) -> (Store, Settings) {
        let store = Store::open(&tmp.join("home")).unwrap();
        let s = Settings { download_dir: tmp.join("lib").display().to_string(), ..Default::default() };
        let dir = tmp.join("lib/Trade/11.5.20.84");
        fs::create_dir_all(&dir).unwrap();
        for (n, b) in files {
            fs::write(dir.join(n), b).unwrap();
        }
        (store, s)
    }

    #[test]
    fn installs_from_setup_zip() {
        let tmp = tempfile::tempdir().unwrap();
        let zip = onec_releases_mock::file_bytes(r"Trade\11_5_20_84\Trade_11_5_20_84.setup.zip");
        let (store, s) = release(tmp.path(), &[("Trade_11_5_20_84.setup.zip", zip), ("1cv8.cfu", b"u".to_vec())]);
        let t = tmp.path().join("tmplts");
        let pkg = find_package(&tmp.path().join("lib/Trade/11.5.20.84")).unwrap();
        assert!(matches!(&pkg, Package::Zip(_, n) if n == "1cv8.efd"));
        assert_eq!(peek(&pkg).unwrap().files.len(), 3);
        let r = install(&store, &s, Kind::Config, "Trade", "11.5.20.84", Some(&t), &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.files, 3);
        assert_eq!(r.folders, vec![t.join("1c/Trade/11_5_20_84").display().to_string()]);
        assert!(t.join("1c/Trade/11_5_20_84/1cv8.cf").is_file());
        // And the template is now found as local: the release shows as installed.
        let local = crate::local::templates(std::slice::from_ref(&t));
        assert_eq!((local[0].name.as_str(), local[0].version.as_str()), ("Trade", "11.5.20.84"));
    }

    #[test]
    fn plain_efd_and_honest_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let efd = onec_releases_mock::efd(&[(r"1c\Trade\11_5_20_84\1cv8.cf", b"cf".to_vec())], "UT", "1C");
        let (store, s) = release(tmp.path(), &[("1cv8.efd", efd)]);
        let r = install(&store, &s, Kind::Config, "Trade", "11.5.20.84", Some(&tmp.path().join("t")), &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.name, "UT");

        let tmp = tempfile::tempdir().unwrap();
        let (store, s) = release(tmp.path(), &[("1cv8.cfu", b"u".to_vec())]);
        let e = install(&store, &s, Kind::Config, "Trade", "11.5.20.84", None, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains("файл обновления"), "{e}");
        let (store, s) = release(tmp.path(), &[("setup.rar", b"r".to_vec())]);
        let e = install(&store, &s, Kind::Config, "Trade", "11.5.20.84", None, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains("не найден 1cv8.efd"), "{e}");
        let e = install(&store, &s, Kind::Platform, "Trade", "11.5.20.84", None, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains("установщик"), "{e}");
        let e = install(&store, &s, Kind::Config, "Nope", "1.0", None, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(e.contains("не скачан"), "{e}");
        // A recorded download outside any library is found too.
        let other = tmp.path().join("elsewhere");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("x.zip"), b"x").unwrap();
        store.add_download(Downloaded { nick: "X".into(), version: "1".into(), file: other.join("x.zip").display().to_string(), ..Default::default() }).unwrap();
        assert_eq!(release_dir(&store, &s, "X", "1"), Some(other));
    }
}
