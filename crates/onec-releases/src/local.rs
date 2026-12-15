//! What is already on this computer, and how it compares with the site's releases.
//! Platform and EDT discovery is onec-core's (shared with the launcher); templates and downloads are here.
//!
//! * Platforms: one folder per version (`8.3.25.1394`) under the standard install roots.
//! * 1C:EDT: folders whose name holds "edt" and a version, under the 1C:EDT Start
//!   installations folder and the component folder.
//! * Configurations: the template catalog `tmplts/<vendor>/<Config>/<1_2_3_4>`.
//! * Downloads: the registry kept by 1C_Loader.

use crate::model::{Downloaded, Kind, LocalItem, Product, Release, ReleaseStatus};
use crate::store::Settings;
use crate::version;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn extra(list: &[String]) -> impl Iterator<Item = PathBuf> + '_ {
    list.iter().filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Standard platform folders (onec-core) when on, then the user's own.
pub fn platform_roots(s: &Settings) -> Vec<PathBuf> {
    onec_core::default_roots().into_iter().filter(|_| s.standard_roots).chain(extra(&s.platform_roots)).collect()
}

/// Standard EDT folders (onec-core) when on, then the user's own.
pub fn edt_roots(s: &Settings) -> Vec<PathBuf> {
    onec_core::default_edt_roots().into_iter().filter(|_| s.standard_roots).chain(extra(&s.edt_roots)).collect()
}

pub fn template_roots(s: &Settings) -> Vec<PathBuf> {
    // 1C's default, where 1C itself keeps templates (1cestart.cfg), and the folder «Установить» writes to.
    let from_1c = onec_core::templates_from_cfg(&onec_core::cestart_cfg());
    let mut v: Vec<PathBuf> = std::iter::once(onec_core::default_templates()).chain(from_1c).filter(|_| s.standard_roots).chain(extra(&s.template_roots)).collect();
    if !s.templates_dir.trim().is_empty() {
        v.push(PathBuf::from(s.templates_dir.trim()));
    }
    v.dedup();
    v
}

fn subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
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

/// Installed platforms (onec-core finds them), oldest first.
pub fn platforms(roots: &[PathBuf]) -> Vec<LocalItem> {
    onec_core::find_platforms(roots)
        .into_iter()
        .map(|p| LocalItem { kind: Kind::Platform, name: "1cv8".into(), version: p.version_text(), location: p.dir().display().to_string(), source: "installed".into() })
        .collect()
}

/// Installed 1C:EDT (onec-core finds them).
pub fn edts(roots: &[PathBuf]) -> Vec<LocalItem> {
    onec_core::find_edts(roots)
        .into_iter()
        .map(|e| LocalItem { kind: Kind::Edt, name: "1C:EDT".into(), version: e.version, location: e.dir.display().to_string(), source: "installed".into() })
        .collect()
}

pub fn templates(roots: &[PathBuf]) -> Vec<LocalItem> {
    let mut out = vec![];
    for root in roots {
        for (_, vendor) in subdirs(root) {
            for (config, cdir) in subdirs(&vendor) {
                for (ver, vdir) in subdirs(&cdir) {
                    if version::parts(&ver).len() >= 3 {
                        out.push(LocalItem { kind: Kind::Config, name: config.clone(), version: ver.replace('_', "."), location: vdir.display().to_string(), source: "template".into() });
                    }
                }
            }
        }
    }
    out
}

pub fn downloaded(downloads: &[Downloaded], products: &[Product]) -> Vec<LocalItem> {
    let mut seen = std::collections::HashSet::new();
    downloads
        .iter()
        .filter(|d| seen.insert((d.nick.clone(), d.version.clone())))
        .map(|d| {
            let kind = products.iter().find(|p| p.nick == d.nick).map(|p| p.kind).unwrap_or_else(|| Kind::guess(&d.nick, ""));
            let folder = Path::new(&d.file).parent().map(|p| p.display().to_string()).unwrap_or_default();
            LocalItem { kind, name: d.nick.clone(), version: d.version.clone(), location: folder, source: "downloaded".into() }
        })
        .collect()
}

/// Everything installed (platforms, EDT, templates); downloads are added by the caller.
pub fn scan(s: &Settings) -> Vec<LocalItem> {
    let mut v = platforms(&platform_roots(s));
    v.extend(edts(&edt_roots(s)));
    v.extend(templates(&template_roots(s)));
    v
}

/// "Platform83" → [8, 3]: the platform line a product stands for.
fn platform_line(nick: &str) -> Vec<u64> {
    let digits: String = nick.chars().filter(char::is_ascii_digit).collect();
    match digits.len() {
        2 => digits.chars().map(|c| c.to_digit(10).unwrap() as u64).collect(),
        _ => vec![],
    }
}

/// Does a local item belong to this product?
pub fn belongs(item: &LocalItem, p: &Product, aliases: &BTreeMap<String, String>) -> bool {
    match (p.kind, item.kind) {
        _ if item.source == "downloaded" => item.name == p.nick,
        (Kind::Platform, Kind::Platform) => version::parts(&item.version).starts_with(&platform_line(&p.nick)),
        (Kind::Edt, Kind::Edt) => true,
        (_, Kind::Config) => {
            let (n, i) = (p.nick.to_lowercase(), item.name.to_lowercase());
            aliases.get(&p.nick).is_some_and(|a| a.eq_ignore_ascii_case(&item.name)) || n == i || (i.len() >= 3 && n.starts_with(&i))
        }
        _ => false,
    }
}

fn same_release(kind: Kind, release: &str, local: &str) -> bool {
    if kind == Kind::Edt {
        // EDT Start names folders by line ("2024.2"), components by full build ("2024.2.6.7").
        version::matches(local, release) || version::matches(release, local)
    } else {
        version::parts(release) == version::parts(local)
    }
}

/// Each release with marks: installed here, downloaded by 1C_Loader, newer than anything local.
pub fn status(p: &Product, releases: &[Release], local: &[LocalItem], aliases: &BTreeMap<String, String>) -> Vec<ReleaseStatus> {
    let mine: Vec<&LocalItem> = local.iter().filter(|i| belongs(i, p, aliases)).collect();
    let newest = mine.iter().map(|i| i.version.as_str()).max_by(|a, b| version::cmp(a, b));
    releases
        .iter()
        .map(|r| ReleaseStatus {
            release: r.clone(),
            installed: mine.iter().any(|i| i.source != "downloaded" && same_release(p.kind, &r.version, &i.version)),
            downloaded: mine.iter().any(|i| i.source == "downloaded" && i.version == r.version),
            newer: newest.is_some_and(|n| version::cmp(&r.version, n).is_gt() && !(p.kind == Kind::Edt && version::matches(n, &r.version))),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, "").unwrap();
    }

    fn rel(v: &str) -> Release {
        Release { version: v.into(), ..Default::default() }
    }

    #[test]
    fn finds_local_things() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        touch(&r.join("pl/8.3.25.1394/1cv8"));
        touch(&r.join("pl/8.3.24.1342/bin/1cv8.exe"));
        touch(&r.join("pl/8.5.1.1150/ibcmd"));
        fs::create_dir_all(r.join("pl/8.3.9.1/empty")).unwrap();
        fs::create_dir_all(r.join("pl/common")).unwrap();
        fs::create_dir_all(r.join("edt/1C_EDT 2024.2")).unwrap();
        fs::create_dir_all(r.join("edt/1c-edt-2024.1.5+4-x86_64")).unwrap();
        fs::create_dir_all(r.join("edt/1c-enterprise-ruby-1.0")).unwrap();
        fs::create_dir_all(r.join("tm/1c/Trade/11_4_13_71")).unwrap();
        fs::create_dir_all(r.join("tm/1c/Trade/readme")).unwrap();

        let p: Vec<String> = platforms(&[r.join("pl"), r.join("none")]).into_iter().map(|i| i.version).collect();
        assert_eq!(p, ["8.3.24.1342", "8.3.25.1394", "8.5.1.1150"]);
        let e: Vec<String> = edts(&[r.join("edt")]).into_iter().map(|i| i.version).collect();
        assert_eq!(e, ["2024.2", "2024.1.5.4"]);
        let tm = templates(&[r.join("tm")]);
        assert_eq!((tm.len(), tm[0].name.as_str(), tm[0].version.as_str()), (1, "Trade", "11.4.13.71"));
    }

    #[test]
    fn marks_releases() {
        let item = |kind, name: &str, v: &str, src: &str| LocalItem { kind, name: name.into(), version: v.into(), location: String::new(), source: src.into() };
        let local = vec![
            item(Kind::Platform, "1cv8", "8.3.24.1342", "installed"),
            item(Kind::Platform, "1cv8", "8.5.1.1150", "installed"),
            item(Kind::Edt, "1C:EDT", "2024.1.5.4", "installed"),
            item(Kind::Config, "Trade", "11.4.13.71", "template"),
            item(Kind::Platform, "Platform83", "8.3.9.2170", "downloaded"),
        ];
        let prod = |nick: &str, kind| Product { nick: nick.into(), kind, ..Default::default() };
        let no = BTreeMap::new();

        let s = status(&prod("Platform83", Kind::Platform), &[rel("8.3.25.1394"), rel("8.3.24.1342"), rel("8.3.9.2170")], &local, &no);
        let m: Vec<(bool, bool, bool)> = s.iter().map(|x| (x.installed, x.downloaded, x.newer)).collect();
        assert_eq!(m, [(false, false, true), (true, false, false), (false, true, false)]);

        let s = status(&prod("DevelopmentTools10", Kind::Edt), &[rel("2024.2.6"), rel("2024.1.5")], &local, &no);
        assert_eq!((s[0].installed, s[0].newer, s[1].installed), (false, true, true));

        let s = status(&prod("Trade110", Kind::Config), &[rel("11.4.13.71")], &local, &no);
        assert!(s[0].installed);
        let s = status(&prod("UT", Kind::Config), &[rel("11.4.13.71")], &local, &no);
        assert!(!s[0].installed);
        let aliases = BTreeMap::from([("UT".to_string(), "Trade".to_string())]);
        assert!(status(&prod("UT", Kind::Config), &[rel("11.4.13.71")], &local, &aliases)[0].installed);
    }
}
