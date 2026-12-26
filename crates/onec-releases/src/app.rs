//! The use cases the CLI and the window share: sign in, read the catalog (from cache or the
//! site), download chosen files, and compare with what is local.

use crate::local;
use crate::model::{Downloaded, FileEntry, LocalItem, Product, Release, ReleaseStatus};
use crate::secret;
use crate::site::{Result, Site, SiteError, part_path};
use crate::store::{Cached, Settings, Store, files_key, now};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

pub struct App {
    pub store: Store,
    pub settings: Settings,
    site: Option<Site>,
}

/// Progress of a batch: file index (from 0), file count, file name, bytes done, bytes total.
pub type BatchProgress<'a> = &'a mut dyn FnMut(usize, usize, &str, u64, Option<u64>);

impl App {
    pub fn open(store: Store) -> App {
        let settings = store.settings();
        let mut app = App { store, settings, site: None };
        app.adopt(app.settings.clone());
        app
    }

    /// Takes the saved settings as the current ones; the site from the environment wins for this run.
    fn adopt(&mut self, mut s: Settings) {
        if let Some(site) = crate::env("SITE") {
            s.site = site;
        }
        self.settings = s;
    }

    pub fn open_default() -> std::io::Result<App> {
        Ok(App::open(Store::open_default()?))
    }

    fn new_site(&self) -> Result<Site> {
        Site::new(&self.settings.site, Duration::from_millis(self.settings.interval_ms))
    }

    /// Signs in with these credentials; on success remembers the login (JSON) and, when
    /// `remember`, the password (OS keyring, or the encrypted `auth.json`).
    pub fn login(&mut self, user: &str, password: &str, remember: bool) -> Result<secret::Saved> {
        let site = self.new_site()?;
        site.login(user, password)?;
        self.site = Some(site);
        let saved = self.store.update_settings(|s| {
            s.login = user.to_string();
            Ok(())
        });
        self.adopt(saved.map_err(SiteError::Io)?);
        let portable = crate::store::portable() && crate::env("HOME").is_none();
        Ok(if remember { secret::save(self.store.dir(), user, password, portable) } else { secret::Saved::No })
    }

    /// The saved password for the saved login, if any (environment, keyring, `auth.json`).
    pub fn saved_password(&self) -> Option<String> {
        let login = &self.settings.login;
        if login.is_empty() { None } else { secret::load(self.store.dir(), login) }
    }

    pub fn logout(&mut self) -> std::result::Result<(), String> {
        self.site = None;
        secret::delete(self.store.dir(), &self.settings.login)
    }

    /// A signed-in session, signing in with the saved login and keyring password if needed.
    pub fn site(&mut self) -> Result<&Site> {
        if self.site.is_none() {
            let login = self.settings.login.clone();
            if login.is_empty() {
                return Err(SiteError::NotLoggedIn);
            }
            let Some(pw) = secret::load(self.store.dir(), &login) else {
                if secret::file_unreadable(self.store.dir(), &login) {
                    return Err(SiteError::BadCredentials(format!(
                        "сохранённый пароль ({}) сделан на другом компьютере или под другим пользователем — войдите снова: `1C_Loader login`",
                        secret::AUTH_FILE
                    )));
                }
                return Err(SiteError::NotLoggedIn);
            };
            let site = self.new_site()?;
            site.login(&login, &pw)?;
            self.site = Some(site);
        }
        Ok(self.site.as_ref().unwrap())
    }

    pub fn products(&mut self, refresh: bool) -> Result<Vec<Product>> {
        let mut cat = self.store.catalog();
        if refresh || cat.products.is_empty() {
            let products = self.site()?.products()?;
            cat = self.store.update_catalog(|c| {
                c.products = products;
                c.updated = now();
            })?;
        }
        Ok(cat.products)
    }

    pub fn product(&mut self, nick: &str) -> Product {
        let cat = self.store.catalog();
        cat.products.into_iter().find(|p| p.nick == nick).unwrap_or_else(|| Product {
            kind: crate::model::Kind::guess(nick, ""),
            nick: nick.to_string(),
            ..Default::default()
        })
    }

    pub fn releases(&mut self, nick: &str, refresh: bool) -> Result<Vec<Release>> {
        let mut cat = self.store.catalog();
        if refresh || !cat.releases.contains_key(nick) {
            let items = self.site()?.releases(nick)?;
            cat = self.store.update_catalog(|c| {
                c.releases.insert(nick.to_string(), Cached { updated: now(), items });
            })?;
        }
        Ok(cat.releases[nick].items.clone())
    }

    pub fn files(&mut self, nick: &str, version: &str, refresh: bool) -> Result<Vec<FileEntry>> {
        let key = files_key(nick, version);
        let mut cat = self.store.catalog();
        if refresh || !cat.files.contains_key(&key) {
            let items = self.site()?.files(nick, version)?;
            cat = self.store.update_catalog(|c| {
                c.files.insert(key.clone(), Cached { updated: now(), items });
            })?;
        }
        Ok(cat.files[&key].items.clone())
    }

    /// Where a file goes: `<download_dir>/<nick>/<version>/<name>`.
    pub fn target(&self, out: Option<&Path>, nick: &str, version: &str, f: &FileEntry) -> PathBuf {
        let root = out.map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(&self.settings.download_dir));
        root.join(safe(nick)).join(safe(version)).join(safe(&f.name))
    }

    /// Downloads the chosen files one after another. Files already complete on disk are skipped.
    pub fn download(&mut self, nick: &str, version: &str, chosen: &[FileEntry], out: Option<&Path>, progress: BatchProgress, cancel: &AtomicBool) -> Result<Vec<PathBuf>> {
        let mut done = vec![];
        let known = self.store.downloads();
        for (i, f) in chosen.iter().enumerate() {
            let dest = self.target(out, nick, version, f);
            let recorded = known.iter().any(|d| d.nick == nick && d.version == version && d.path == f.path && Path::new(&d.file) == dest);
            if recorded && dest.is_file() && !part_path(&dest).exists() {
                let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
                progress(i, chosen.len(), &f.name, size, Some(size));
                done.push(dest);
                continue;
            }
            let size = {
                let site = self.site()?;
                site.download(nick, version, &f.path, &dest, &mut |d, t| progress(i, chosen.len(), &f.name, d, t), cancel)?
            };
            self.store.add_download(Downloaded { nick: nick.into(), version: version.into(), path: f.path.clone(), file: dest.display().to_string(), size, at: now() })?;
            done.push(dest);
        }
        Ok(done)
    }

    /// Changes the settings the window may change (not the login, not the libraries — see
    /// [`crate::library`]) from a JSON object, validates, saves. The pause never goes below 500 ms.
    pub fn apply_settings(&mut self, patch: &serde_json::Value) -> std::result::Result<(), String> {
        let obj = patch.as_object().ok_or("нужен объект JSON")?;
        let text = |v: &serde_json::Value| v.as_str().map(|x| x.trim().to_string()).ok_or_else(|| "ожидалась строка".to_string());
        let list = |v: &serde_json::Value| -> std::result::Result<Vec<String>, String> {
            let a = v.as_array().ok_or("ожидался список")?;
            Ok(a.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
        };
        let saved = self.store.update_settings(|s| {
            for (k, v) in obj {
                match k.as_str() {
                    "interval_ms" => s.interval_ms = v.as_u64().ok_or("пауза — число миллисекунд")?.max(500),
                    "standard_roots" => s.standard_roots = v.as_bool().ok_or("standard_roots — да/нет")?,
                    "platform_roots" => s.platform_roots = list(v)?,
                    "edt_roots" => s.edt_roots = list(v)?,
                    "template_roots" => s.template_roots = list(v)?,
                    "templates_dir" => s.templates_dir = text(v)?,
                    "ibases_path" => s.ibases_path = text(v)?,
                    "site" => s.site = text(v)?,
                    "aliases" => {
                        let m = v.as_object().ok_or("псевдонимы — объект КОД: Папка")?;
                        s.aliases = m.iter().filter_map(|(a, b)| Some((a.trim().to_string(), b.as_str()?.trim().to_string()))).filter(|(a, b)| !a.is_empty() && !b.is_empty()).collect();
                    }
                    other => return Err(format!("эту настройку здесь не меняют: {other}")),
                }
            }
            Ok(())
        })?;
        self.adopt(saved);
        Ok(())
    }

    /// Applies a change to the settings and saves it. The change is made to the settings as saved now
    /// (under a file lock), so what another process (the window, the CLI) saved meanwhile stays.
    pub fn edit_settings(&mut self, f: impl FnOnce(&mut Settings) -> std::result::Result<(), String>) -> std::result::Result<(), String> {
        let saved = self.store.update_settings(f)?;
        self.adopt(saved);
        Ok(())
    }

    /// The download folder is the default library's folder.
    pub fn set_download_dir(&mut self, path: &str) -> std::result::Result<(), String> {
        let path = path.trim().to_string();
        if path.is_empty() {
            return Err("Укажите папку".into());
        }
        self.edit_settings(|s| {
            crate::library::set_default_path(s, &path);
            Ok(())
        })
    }

    /// Installed things plus 1C_Loader's downloads.
    pub fn local(&self) -> Vec<LocalItem> {
        let mut v = local::scan(&self.settings);
        let products = self.store.catalog().products;
        v.extend(local::downloaded(&self.store.downloads(), &products));
        // Releases sitting in a library count as downloaded even without a record (copied by hand).
        for r in crate::library::info(&self.settings).into_iter().flat_map(|l| l.releases) {
            if !v.iter().any(|i| i.source == "downloaded" && i.name == r.nick && i.version == r.version) {
                let kind = products.iter().find(|p| p.nick == r.nick).map(|p| p.kind).unwrap_or_else(|| crate::model::Kind::guess(&r.nick, ""));
                v.push(LocalItem { kind, name: r.nick, version: r.version, location: r.path, source: "downloaded".into() });
            }
        }
        v
    }

    pub fn status(&mut self, nick: &str, refresh: bool) -> Result<(Product, Vec<ReleaseStatus>)> {
        let rel = self.releases(nick, refresh)?;
        let p = self.product(nick);
        let st = local::status(&p, &rel, &self.local(), &self.settings.aliases);
        Ok((p, st))
    }
}

/// A path segment safe on every OS.
fn safe(s: &str) -> String {
    let t: String = s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    match t.trim_matches(['.', ' ']) {
        "" => "_".into(),
        x => x.to_string(),
    }
}

/// Files whose name or title matches any of `patterns` (`*` and `?` wildcards, case ignored).
pub fn select<'a>(files: &'a [FileEntry], patterns: &[String]) -> Vec<&'a FileEntry> {
    files
        .iter()
        .filter(|f| patterns.iter().any(|p| glob(p, &f.name) || glob(p, &f.title)))
        .collect()
}

pub fn glob(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match (p.first(), t.first()) {
            (None, None) => true,
            (Some('*'), _) => go(&p[1..], t) || (!t.is_empty() && go(p, &t[1..])),
            (Some('?'), Some(_)) => go(&p[1..], &t[1..]),
            (Some(a), Some(b)) => a == b && go(&p[1..], &t[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    go(&p, &t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::open(Store::open(tmp.path()).unwrap());
        app.apply_settings(&serde_json::json!({"interval_ms": 10, "standard_roots": false, "platform_roots": [" /a ", ""], "aliases": {"Trade110": "Trade"}}))
            .unwrap();
        let s = Store::open(tmp.path()).unwrap().settings();
        assert_eq!((s.interval_ms, s.standard_roots, s.platform_roots.clone()), (500, false, vec!["/a".to_string()]));
        assert_eq!(s.aliases.get("Trade110").map(String::as_str), Some("Trade"));
        assert!(app.apply_settings(&serde_json::json!({"login": "x"})).is_err());
        assert!(app.apply_settings(&serde_json::json!({"interval_ms": "x"})).is_err());
        assert_eq!(Store::open(tmp.path()).unwrap().settings().login, "");
    }

    #[test]
    fn globbing() {
        assert!(glob("deb64*", "deb64_8_3_25_1394.zip"));
        assert!(glob("*WINDOWS64*", "windows64full_8_3_25.rar"));
        assert!(!glob("deb64", "deb64_8.zip"));
        assert!(glob("1cv8.cf?", "1cv8.cfu"));
    }

    #[test]
    fn safe_names() {
        assert_eq!(safe(r"a\b:c"), "a_b_c");
        assert_eq!(safe(".."), "_");
    }
}
