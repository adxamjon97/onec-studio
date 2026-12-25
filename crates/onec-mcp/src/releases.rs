//! Releases (crate onec-releases) as the loader keeps them: the catalog cache read from releases.1c.ru, what is
//! installed or downloaded on this computer, the release libraries. Read only and offline: refreshing the
//! catalog and downloading need the user's portal login and stay with `1studio-cli release` and the window.

use std::path::Path;

use anyhow::{Result, anyhow};
use onec_releases::model::Kind;
use onec_releases::{App, Store, library, local, store::files_key};
use serde_json::{Value, json};

fn app(home: Option<&Path>) -> Result<App> {
    let store = match home {
        Some(d) => Store::open(d)?,
        None => Store::open_default()?,
    };
    Ok(App::open(store))
}

fn kind(s: &str) -> Result<Option<Kind>> {
    if s.is_empty() {
        return Ok(None);
    }
    serde_json::from_value(json!(s.to_lowercase()))
        .map(Some)
        .map_err(|_| anyhow!("kind: platform, edt, config or other, got {s:?}"))
}

/// Products of the cached catalog (platform, EDT, configurations…), filtered by nick or name and kind.
pub fn products(home: Option<&Path>, query: &str, kind_s: &str) -> Result<Value> {
    let k = kind(kind_s)?;
    let cat = app(home)?.store.catalog();
    let q = query.to_lowercase();
    let list: Vec<_> = cat
        .products
        .iter()
        .filter(|p| k.is_none_or(|k| p.kind == k))
        .filter(|p| {
            q.is_empty() || p.nick.to_lowercase().contains(&q) || p.name.to_lowercase().contains(&q)
        })
        .collect();
    Ok(json!({"updated": cat.updated, "products": list}))
}

fn not_cached(what: &str, cmd: &str) -> anyhow::Error {
    anyhow!(
        "{what} not in the local catalog: the user can read it from the site with `1studio-cli release {cmd}`"
    )
}

/// Cached versions of a product, newest first, marked installed / downloaded / newer than everything local.
pub fn versions(home: Option<&Path>, nick: &str, limit: usize) -> Result<Value> {
    let mut a = app(home)?;
    let cat = a.store.catalog();
    let cached = cat
        .releases
        .get(nick)
        .ok_or_else(|| not_cached(&format!("versions of {nick}"), &format!("releases {nick}")))?;
    let p = a.product(nick);
    let st = local::status(&p, &cached.items, &a.local(), &a.settings.aliases);
    Ok(json!({
        "product": p,
        "updated": cached.updated,
        "total": st.len(),
        "releases": st.into_iter().take(limit).collect::<Vec<_>>(),
    }))
}

/// Cached files of a version and whether each is already in the download folder.
pub fn files(home: Option<&Path>, nick: &str, version: &str) -> Result<Value> {
    let a = app(home)?;
    let cat = a.store.catalog();
    let cached = cat.files.get(&files_key(nick, version)).ok_or_else(|| {
        not_cached(
            &format!("files of {nick} {version}"),
            &format!("files {nick} {version}"),
        )
    })?;
    let list: Vec<Value> = cached
        .items
        .iter()
        .map(|f| {
            let mut v = json!(f);
            v["downloaded"] = json!(a.target(None, nick, version, f).is_file());
            v
        })
        .collect();
    Ok(json!({"updated": cached.updated, "files": list}))
}

/// Platforms, EDT, configuration templates and downloads found on this computer.
pub fn local(home: Option<&Path>, kind_s: &str) -> Result<Value> {
    let k = kind(kind_s)?;
    let items: Vec<_> = app(home)?
        .local()
        .into_iter()
        .filter(|i| k.is_none_or(|k| i.kind == k))
        .collect();
    Ok(json!(items))
}

/// Release libraries (storage folders): path, disk space, releases in each.
pub fn libraries(home: Option<&Path>) -> Result<Value> {
    Ok(json!(library::info(&app(home)?.settings)))
}
