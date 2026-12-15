//! Catalog pages → values. Links are found by their URL pattern, which has been stable for
//! years, rather than by table layout or CSS classes, which change with redesigns:
//!
//! * product:  `/project/<nick>`
//! * release:  `/version_files?nick=<nick>&ver=<version>`
//! * file:     `/version_file?nick=<nick>&ver=<version>&path=<path>`
//! * download: the "Скачать дистрибутив" link on a file page (a mirror URL).

use crate::model::{FileEntry, Kind, Product, Release};
use regex::Regex;
use scraper::{ElementRef, Html, Selector};
use std::collections::HashSet;
use std::sync::LazyLock;
use url::Url;

static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{2}\.\d{2}\.\d{2,4}\b").unwrap());
static A: LazyLock<Selector> = LazyLock::new(|| Selector::parse("a[href]").unwrap());
static FORM: LazyLock<Selector> = LazyLock::new(|| Selector::parse("form").unwrap());
static INPUT: LazyLock<Selector> = LazyLock::new(|| Selector::parse("input").unwrap());
static ERROR: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse(".alert, .error, .errors, #error, [id*='error'], [class*='error']").unwrap());

fn text(el: &ElementRef) -> String {
    el.text().collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `href` resolved against `base`.
fn resolve(base: &Url, href: &str) -> Option<Url> {
    base.join(href.trim()).ok()
}

fn query(u: &Url, key: &str) -> Option<String> {
    u.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
}

/// The table row around a link, if any.
fn row<'a>(el: &ElementRef<'a>) -> Option<ElementRef<'a>> {
    el.ancestors().filter_map(ElementRef::wrap).find(|e| e.value().name() == "tr")
}

fn links<'a>(doc: &'a Html, base: &Url) -> Vec<(ElementRef<'a>, Url)> {
    doc.select(&A)
        .filter_map(|a| Some((a, resolve(base, a.value().attr("href")?)?)))
        .collect()
}

fn base_url() -> Url {
    Url::parse("https://releases.1c.ru/").unwrap()
}

/// Products on the overview page (`/total`).
pub fn products(html: &str) -> Vec<Product> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (a, u) in links(&doc, &base_url()) {
        let Some(nick) = u.path().strip_prefix("/project/") else { continue };
        let nick = nick.trim_end_matches('/');
        let name = text(&a);
        if nick.is_empty() || nick.contains('/') || name.is_empty() || !seen.insert(nick.to_string()) {
            continue;
        }
        let (mut latest, mut date) = (String::new(), String::new());
        if let Some(tr) = row(&a) {
            latest = links_in(&tr)
                .into_iter()
                .find(|u| u.path().ends_with("/version_files") && query(u, "nick").as_deref() == Some(nick))
                .and_then(|u| query(&u, "ver"))
                .unwrap_or_default();
            date = DATE.find(&text(&tr)).map(|m| m.as_str().to_string()).unwrap_or_default();
        }
        out.push(Product { kind: Kind::guess(nick, &name), nick: nick.to_string(), name, latest, date });
    }
    out
}

fn links_in(el: &ElementRef) -> Vec<Url> {
    el.select(&A)
        .filter_map(|a| resolve(&base_url(), a.value().attr("href")?))
        .collect()
}

/// Releases on a product page (`/project/<nick>`), in page order.
pub fn releases(html: &str, nick: &str) -> Vec<Release> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (a, u) in links(&doc, &base_url()) {
        if !u.path().ends_with("/version_files") {
            continue;
        }
        if query(&u, "nick").is_some_and(|n| n != nick) {
            continue;
        }
        let Some(version) = query(&u, "ver").filter(|v| !v.is_empty()) else { continue };
        if !seen.insert(version.clone()) {
            continue;
        }
        let (mut date, mut note) = (String::new(), String::new());
        if let Some(tr) = row(&a) {
            let cells: Vec<String> = tr
                .children()
                .filter_map(ElementRef::wrap)
                .map(|td| text(&td))
                .filter(|t| !t.is_empty() && *t != version)
                .collect();
            for c in &cells {
                if date.is_empty() && let Some(m) = DATE.find(c) {
                    date = m.as_str().to_string();
                    continue;
                }
                if !note.is_empty() {
                    note.push_str(" · ");
                }
                note.push_str(c);
            }
        }
        out.push(Release { version, date, note });
    }
    out
}

/// Files on a release page (`/version_files?...`).
pub fn files(html: &str) -> Vec<FileEntry> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (a, u) in links(&doc, &base_url()) {
        if !u.path().ends_with("/version_file") {
            continue;
        }
        let Some(path) = query(&u, "path").filter(|p| !p.is_empty()) else { continue };
        if !seen.insert(path.clone()) {
            continue;
        }
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        out.push(FileEntry { title: text(&a), name, path, section: String::new() });
    }
    out
}

/// Download URLs on a file page, best first: "Скачать дистрибутив" links, then mirror-looking links.
pub fn download_links(html: &str, page: &Url) -> Vec<Url> {
    let doc = Html::parse_document(html);
    let mut scored: Vec<(u8, Url)> = links(&doc, page)
        .into_iter()
        .filter_map(|(a, u)| {
            let t = text(&a).to_lowercase();
            let score = if t.starts_with("скачать дистрибутив") {
                0
            } else if t.contains("скачать") {
                1
            } else if u.path().contains("/public/file/get") {
                2
            } else {
                return None;
            };
            matches!(u.scheme(), "http" | "https").then_some((score, u))
        })
        .collect();
    scored.sort_by_key(|(s, _)| *s);
    let mut seen = HashSet::new();
    scored.into_iter().map(|(_, u)| u).filter(|u| seen.insert(u.to_string())).collect()
}

/// A login form found on a page: where to post and what to send.
#[derive(Debug, PartialEq)]
pub struct LoginForm {
    pub action: Url,
    /// Hidden and default fields as the page has them (`execution`, `_eventId`, ...).
    pub fields: Vec<(String, String)>,
    pub user_field: String,
    pub password_field: String,
}

impl LoginForm {
    pub fn body(&self, user: &str, password: &str) -> Vec<(String, String)> {
        let mut f: Vec<(String, String)> = self
            .fields
            .iter()
            .filter(|(k, _)| *k != self.user_field && *k != self.password_field)
            .cloned()
            .collect();
        f.push((self.user_field.clone(), user.to_string()));
        f.push((self.password_field.clone(), password.to_string()));
        f
    }
}

/// The form with a password field on `html`, if the page is a login page.
pub fn login_form(html: &str, page: &Url) -> Option<LoginForm> {
    let doc = Html::parse_document(html);
    for form in doc.select(&FORM) {
        let inputs: Vec<_> = form.select(&INPUT).collect();
        let Some(pw) = inputs.iter().find(|i| i.value().attr("type") == Some("password")) else { continue };
        let password_field = pw.value().attr("name").unwrap_or("password").to_string();
        let user_field = inputs
            .iter()
            .find(|i| matches!(i.value().attr("type").unwrap_or("text"), "text" | "email") && i.value().attr("name").is_some())
            .and_then(|i| i.value().attr("name"))
            .unwrap_or("username")
            .to_string();
        let mut fields = Vec::new();
        for i in &inputs {
            let v = i.value();
            let (Some(name), ty) = (v.attr("name"), v.attr("type").unwrap_or("text")) else { continue };
            match ty {
                "checkbox" => {
                    if name.to_lowercase().contains("remember") {
                        fields.push((name.to_string(), v.attr("value").unwrap_or("true").to_string()));
                    }
                }
                "submit" | "button" | "image" | "reset" => {}
                _ => fields.push((name.to_string(), v.attr("value").unwrap_or("").to_string())),
            }
        }
        let action = form.value().attr("action").filter(|a| !a.is_empty()).and_then(|a| page.join(a).ok()).unwrap_or_else(|| page.clone());
        return Some(LoginForm { action, fields, user_field, password_field });
    }
    None
}

/// The error text a login page shows after a failed attempt, if any.
pub fn page_error(html: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    doc.select(&ERROR).map(|e| text(&e)).find(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOTAL: &str = r#"<table><tr><td class="nameColumn"><a href="/project/Platform83">Технологическая платформа 8.3</a></td>
        <td><a href="/version_files?nick=Platform83&ver=8.3.25.1394">8.3.25.1394</a></td><td>18.11.24</td></tr>
        <tr><td><a href="https://releases.1c.ru/project/DevelopmentTools10">1C:Enterprise Development Tools</a></td></tr>
        <tr><td><a href="/project/Platform83">dup</a></td></tr></table><a href="/project/">empty</a>"#;

    #[test]
    fn products_by_link_pattern() {
        let p = products(TOTAL);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].nick, "Platform83");
        assert_eq!(p[0].latest, "8.3.25.1394");
        assert_eq!(p[0].date, "18.11.24");
        assert_eq!(p[0].kind, Kind::Platform);
        assert_eq!(p[1].kind, Kind::Edt);
        assert!(p[1].latest.is_empty());
    }

    #[test]
    fn releases_with_dates_and_notes() {
        let html = r#"<table><tr><td><a href="/version_files?nick=Trade&amp;ver=11.5.20.84">11.5.20.84</a></td><td>05.11.26</td><td>8.3.24</td></tr>
            <tr><td><a href="/version_files?nick=Other&ver=1.0">x</a></td></tr>
            <tr><td><a href="/version_files?nick=Trade&ver=11.4.13.71">11.4.13.71</a></td></tr></table>"#;
        let r = releases(html, "Trade");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0], Release { version: "11.5.20.84".into(), date: "05.11.26".into(), note: "8.3.24".into() });
        assert_eq!(r[1].date, "");
    }

    #[test]
    fn files_by_path_param() {
        let html = r#"<a href="/version_file?nick=Platform83&ver=8.3.25.1394&path=Platform%5C8_3_25_1394%5Cdeb64_8_3_25_1394.zip">Технологическая платформа для DEB 64</a>
            <a href="/version_files?nick=Platform83&ver=8.3.25.1394">back</a>"#;
        let f = files(html);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].name, "deb64_8_3_25_1394.zip");
        assert_eq!(f[0].path, r"Platform\8_3_25_1394\deb64_8_3_25_1394.zip");
        assert_eq!(f[0].title, "Технологическая платформа для DEB 64");
    }

    #[test]
    fn download_link_preference() {
        let page = Url::parse("https://releases.1c.ru/version_file?x=1").unwrap();
        let html = r#"<a href="https://dl04.1c.ru/public/file/get/abc">mirror</a>
            <a href="https://dl03.1c.ru/public/file/get/xyz">Скачать дистрибутив</a><a href="javascript:void(0)">Скачать</a>"#;
        let l = download_links(html, &page);
        assert_eq!(l[0].as_str(), "https://dl03.1c.ru/public/file/get/xyz");
        assert_eq!(l[1].as_str(), "https://dl04.1c.ru/public/file/get/abc");
        assert_eq!(l.len(), 2);
    }

    #[test]
    fn login_form_fields() {
        let page = Url::parse("https://login.1c.ru/login?service=x").unwrap();
        let html = r#"<form action="/login?service=https%3A%2F%2Freleases.1c.ru"><input name="username"><input type="password" name="password">
            <input type="hidden" name="execution" value="abc"><input type="hidden" name="_eventId" value="submit">
            <input type="checkbox" name="rememberMe" value="true"><input type="submit" name="go" value="Войти"></form>"#;
        let f = login_form(html, &page).unwrap();
        assert_eq!(f.action.as_str(), "https://login.1c.ru/login?service=https%3A%2F%2Freleases.1c.ru");
        let body = f.body("u", "p");
        assert!(body.contains(&("execution".into(), "abc".into())));
        assert!(body.contains(&("_eventId".into(), "submit".into())));
        assert!(body.contains(&("username".into(), "u".into())));
        assert!(body.contains(&("password".into(), "p".into())));
        assert!(!body.iter().any(|(k, _)| k == "go"));
        assert!(login_form("<form><input name=q></form>", &page).is_none());
    }
}
