//! An HTTP session with releases.1c.ru, made with the user's own credentials.
//!
//! The site sends an unauthenticated visitor to the 1C login service; we fill in the form we
//! find there (with its hidden fields) and follow the redirects back, keeping cookies in
//! memory only. Every request waits for `interval` after the previous one, so the site is
//! never hit faster than one request per interval, downloads included.

use crate::model::{FileEntry, Product, Release};
use crate::parse;
use reqwest::blocking::{Client, Response};
use reqwest::header::{CONTENT_RANGE, RANGE};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use url::Url;

pub const DEFAULT_BASE: &str = "https://releases.1c.ru";

#[derive(Debug, Clone, PartialEq)]
pub enum SiteError {
    Network(String),
    BadCredentials(String),
    NotLoggedIn,
    NotFound(String),
    Http(u16, String),
    Io(String),
    Cancelled,
}

impl fmt::Display for SiteError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            SiteError::Network(e) => write!(f, "Сеть: {e}"),
            SiteError::BadCredentials(e) if e.is_empty() => write!(f, "Вход не удался: неверный логин или пароль"),
            SiteError::BadCredentials(e) => write!(f, "Вход не удался: {e}"),
            SiteError::NotLoggedIn => write!(f, "Нужен вход: выполните `1C_Loader login`"),
            SiteError::NotFound(what) => write!(f, "Не найдено: {what}"),
            SiteError::Http(code, url) => write!(f, "HTTP {code}: {url}"),
            SiteError::Io(e) => write!(f, "Файл: {e}"),
            SiteError::Cancelled => write!(f, "Отменено"),
        }
    }
}

impl std::error::Error for SiteError {}

impl From<reqwest::Error> for SiteError {
    fn from(e: reqwest::Error) -> Self {
        SiteError::Network(e.without_url().to_string())
    }
}

impl From<std::io::Error> for SiteError {
    fn from(e: std::io::Error) -> Self {
        SiteError::Io(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, SiteError>;

/// Download progress: bytes on disk so far, and the full size when the server says it.
pub type Progress<'a> = &'a mut dyn FnMut(u64, Option<u64>);

pub struct Site {
    base: Url,
    http: Client,
    interval: Duration,
    last: Mutex<Option<Instant>>,
}

impl Site {
    /// `base` is the site root (tests point it at the mock); `interval` the pause between requests.
    pub fn new(base: &str, interval: Duration) -> Result<Site> {
        let base = Url::parse(base).map_err(|e| SiteError::Network(format!("{base}: {e}")))?;
        let http = Client::builder()
            .cookie_store(true)
            .user_agent(concat!("1C_Loader/", env!("CARGO_PKG_VERSION"), " (personal downloads)"))
            .connect_timeout(Duration::from_secs(20))
            .timeout(None)
            .build()?;
        Ok(Site { base, http, interval, last: Mutex::new(None) })
    }

    pub fn base(&self) -> &Url {
        &self.base
    }

    fn url(&self, path: &str) -> Url {
        self.base.join(path).expect("relative path")
    }

    fn throttle(&self) {
        let mut last = self.last.lock().unwrap();
        if let Some(t) = *last {
            let wait = self.interval.saturating_sub(t.elapsed());
            if !wait.is_zero() {
                std::thread::sleep(wait);
            }
        }
        *last = Some(Instant::now());
    }

    fn get(&self, url: Url) -> Result<(Url, String)> {
        self.throttle();
        let r = self.http.get(url.clone()).send()?;
        page(r, &url)
    }

    /// A catalog page; fails with `NotLoggedIn` when the site answers with its login form.
    fn catalog_page(&self, url: Url) -> Result<(Url, String)> {
        let (at, html) = self.get(url)?;
        if parse::login_form(&html, &at).is_some() {
            return Err(SiteError::NotLoggedIn);
        }
        // Debugging the parser against the live site: ONEC_LOADER_DUMP_HTML=<folder> keeps each
        // catalog page (never login pages). The pages may show the account name — keep them private.
        if let Some(dir) = crate::env("DUMP_HTML") {
            let name: String = format!("{}{}", at.path(), at.query().map(|q| format!("_{q}")).unwrap_or_default())
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
                .collect();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(Path::new(&dir).join(format!("{}.html", name.trim_matches('_'))), &html);
        }
        Ok((at, html))
    }

    /// Logs in with the user's account. Cookies stay in memory for this session only.
    pub fn login(&self, user: &str, password: &str) -> Result<()> {
        let (at, html) = self.get(self.url("/total"))?;
        let Some(form) = parse::login_form(&html, &at) else {
            return Ok(()); // already signed in
        };
        self.throttle();
        let r = self.http.post(form.action.clone()).form(&form.body(user, password)).send()?;
        let (at, html) = page(r, &form.action)?;
        if parse::login_form(&html, &at).is_some() {
            return Err(SiteError::BadCredentials(parse::page_error(&html).unwrap_or_default()));
        }
        if at.host_str() != self.base.host_str() {
            // Landed somewhere else (e.g. a consent page): reach the catalog to confirm.
            self.catalog_page(self.url("/total"))?;
        }
        Ok(())
    }

    pub fn products(&self) -> Result<Vec<Product>> {
        let (_, html) = self.catalog_page(self.url("/total"))?;
        Ok(parse::products(&html))
    }

    pub fn releases(&self, nick: &str) -> Result<Vec<Release>> {
        // The project page lists only the latest versions; `allUpdates=true` gives all of them.
        let mut u = self.url(&format!("/project/{nick}"));
        u.query_pairs_mut().append_pair("allUpdates", "true");
        let (_, html) = self.catalog_page(u)?;
        let r = parse::releases(&html, nick);
        if r.is_empty() && !html.contains(nick) {
            return Err(SiteError::NotFound(nick.into()));
        }
        Ok(r)
    }

    pub fn files(&self, nick: &str, version: &str) -> Result<Vec<FileEntry>> {
        let mut u = self.url("/version_files");
        u.query_pairs_mut().append_pair("nick", nick).append_pair("ver", version);
        let (_, html) = self.catalog_page(u)?;
        Ok(parse::files(&html))
    }

    /// The mirror URL for one file.
    pub fn download_url(&self, nick: &str, version: &str, path: &str) -> Result<Url> {
        let mut u = self.url("/version_file");
        u.query_pairs_mut().append_pair("nick", nick).append_pair("ver", version).append_pair("path", path);
        let (at, html) = self.catalog_page(u)?;
        if let Some(link) = parse::download_links(&html, &at).into_iter().next() {
            return Ok(link);
        }
        // Text files (news.htm, 1cv8upd.htm) redirect straight to the file itself under /content/.
        if at.path().starts_with("/content/") {
            return Ok(at);
        }
        Err(SiteError::NotFound(format!("ссылка на скачивание {path}")))
    }

    /// Downloads one file to `dest`, resuming a `<dest>.part` left by an earlier attempt.
    pub fn download(&self, nick: &str, version: &str, path: &str, dest: &Path, progress: Progress, cancel: &AtomicBool) -> Result<u64> {
        let url = self.download_url(nick, version, path)?;
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        let part = part_path(dest);
        let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        self.throttle();
        let mut req = self.http.get(url.clone());
        if have > 0 {
            req = req.header(RANGE, format!("bytes={have}-"));
        }
        let mut r = req.send()?;
        let status = r.status().as_u16();
        let resumed = status == 206 && have > 0;
        if !(200..300).contains(&status) {
            return Err(SiteError::Http(status, url.to_string()));
        }
        let wants_html = url.path().starts_with("/content/") || dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("htm") || e.eq_ignore_ascii_case("html"));
        if !wants_html && r.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|t| t.starts_with("text/html")) {
            // A page instead of a file: usually the login form again.
            return Err(SiteError::NotLoggedIn);
        }
        let total = if resumed {
            r.headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.parse().ok())
        } else {
            r.content_length()
        };
        let mut out = OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
        let mut done = if resumed { have } else { 0 };
        progress(done, total);
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(SiteError::Cancelled);
            }
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, total);
        }
        out.flush()?;
        drop(out);
        if let Some(t) = total
            && done != t
        {
            return Err(SiteError::Network(format!("файл оборван: {done} из {t} байт, повторите для докачки")));
        }
        fs::rename(&part, dest)?;
        Ok(done)
    }
}

pub fn part_path(dest: &Path) -> PathBuf {
    let mut p = dest.as_os_str().to_owned();
    p.push(".part");
    PathBuf::from(p)
}

fn page(r: Response, asked: &Url) -> Result<(Url, String)> {
    let at = r.url().clone();
    let status = r.status().as_u16();
    if status == 404 {
        return Err(SiteError::NotFound(asked.to_string()));
    }
    if !(200..300).contains(&status) {
        return Err(SiteError::Http(status, asked.to_string()));
    }
    Ok((at, r.text()?))
}
