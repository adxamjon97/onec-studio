//! `ibases.v8i`: the infobase list 1C's own launcher keeps. Read as an INI file (UTF-8 with or
//! without a BOM, or UTF-16LE); written back line by line so everything we do not touch stays as it
//! was. Every write keeps the previous file as `ibases.v8i.bak` and replaces the list atomically; our own
//! processes change it one at a time under a lock (see `change_raw`), which 1C's launcher does not take.
//!
//! One module for 1C_Launcher (full records: connection, client, parameters; create and update)
//! and 1C_Loader (a list view without credentials; add an existing base, remove from the list).
//! Passwords (`Pwd=` in `Connect`) are never read into memory: nothing here can return them.

use crate::Result;
use crate::folders::read_1c_text;
use crate::fsutil;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Infobase {
    pub name: String,
    /// `File=…`, or `Srvr=…` + `Ref=…`, or `ws=…` (keys in 1C's spelling; `Pwd` is dropped).
    pub connect: BTreeMap<String, String>,
    pub folder: String,
    /// Platform mask such as "8.3" or "8.3.24"; "" = any.
    pub version: String,
    /// Client: Auto, ThinClient or ThickClient.
    pub app: String,
    /// AdditionalParameters: extra 1C switches, e.g. `/L ru`.
    pub params: String,
}

impl Infobase {
    pub fn new(name: &str, connect: &[(&str, &str)]) -> Self {
        Infobase {
            name: name.into(),
            connect: connect
                .iter()
                .map(|(k, v)| (canonical_key(k), (*v).into()))
                .collect(),
            folder: "/".into(),
            version: String::new(),
            app: "Auto".into(),
            params: String::new(),
        }
    }

    /// file | server | web | other
    pub fn kind(&self) -> &'static str {
        let c = &self.connect;
        if c.contains_key("File") {
            "file"
        } else if c.contains_key("Srvr") && c.contains_key("Ref") {
            "server"
        } else if c.contains_key("ws") {
            "web"
        } else {
            "other"
        }
    }

    /// Folder of a file base, `server\base`, or the web address ("" for other kinds).
    pub fn location(&self) -> String {
        let c = &self.connect;
        match self.kind() {
            "file" => c["File"].clone(),
            "server" => format!("{}\\{}", c["Srvr"], c["Ref"]),
            "web" => c["ws"].clone(),
            _ => String::new(),
        }
    }

    /// A file base whose folder is gone gives false; other kinds are always true.
    pub fn exists(&self) -> bool {
        self.kind() != "file" || Path::new(&self.connect["File"]).is_dir()
    }

    /// The list view: what a window or `--json` shows.
    pub fn listed(&self) -> ListedBase {
        ListedBase {
            name: self.name.clone(),
            folder: self.folder.clone(),
            kind: self.kind().into(),
            location: self.location(),
            version: self.version.clone(),
            exists: self.exists(),
        }
    }
}

/// One base of the list as 1C_Loader shows it: no connection details beyond the location.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ListedBase {
    pub name: String,
    /// Group in the 1C launcher, e.g. "/Бухгалтерия".
    pub folder: String,
    /// file | server | web | other
    pub kind: String,
    /// Folder of a file base, `server\base`, or the web address.
    pub location: String,
    /// Platform mask such as "8.3" or "8.5.1.1150"; "" = any.
    pub version: String,
    /// A file base whose folder is gone (false); always true for other kinds.
    pub exists: bool,
}

/// 1C's spelling of the connection keys we use; other keys keep theirs.
fn canonical_key(k: &str) -> String {
    match k.trim().to_lowercase().as_str() {
        "file" => "File".into(),
        "srvr" => "Srvr".into(),
        "ref" => "Ref".into(),
        "ws" => "ws".into(),
        "usr" => "Usr".into(),
        "pwd" => "Pwd".into(),
        _ => k.trim().to_string(),
    }
}

/// `Key="value";Key2=value2` → pairs. Quotes inside quoted values are doubled (`""`).
fn connect_pairs(s: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = s.trim();
    while !rest.is_empty() {
        let Some((key, after)) = rest.split_once('=') else {
            break;
        };
        let key = key.trim().trim_start_matches(';').trim().to_string();
        let after = after.trim_start();
        let (value, tail) = if let Some(q) = after.strip_prefix('"') {
            let mut v = String::new();
            let mut chars = q.char_indices().peekable();
            let mut end = q.len();
            while let Some((i, c)) = chars.next() {
                if c == '"' {
                    if matches!(chars.peek(), Some((_, '"'))) {
                        chars.next();
                        v.push('"');
                    } else {
                        end = i + 1;
                        break;
                    }
                } else {
                    v.push(c);
                }
            }
            (v, &q[end.min(q.len())..])
        } else {
            let end = after.find(';').unwrap_or(after.len());
            (after[..end].trim().to_string(), &after[end..])
        };
        out.push((key, value));
        rest = tail.trim_start_matches([';', ' ']);
    }
    out
}

fn parse_connect(s: &str) -> BTreeMap<String, String> {
    connect_pairs(s)
        .into_iter()
        .map(|(k, v)| (canonical_key(&k), v))
        .filter(|(k, _)| k != "Pwd")
        .collect()
}

/// `(section, key → value)` in file order; a repeated section merges into the first.
fn sections(text: &str) -> Vec<(String, BTreeMap<String, String>)> {
    let mut out: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut current: Option<usize> = None;
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = Some(out.iter().position(|(n, _)| n == name).unwrap_or_else(|| {
                out.push((name.to_string(), BTreeMap::new()));
                out.len() - 1
            }));
        } else if let (Some(i), Some((k, v))) = (current, line.split_once('=')) {
            out[i].1.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

fn records(text: &str) -> Vec<Infobase> {
    sections(text)
        .into_iter()
        .filter_map(|(name, sec)| {
            let get = |k: &str| {
                sec.iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(k))
                    .map(|(_, v)| v.clone())
            };
            let connect = parse_connect(&get("Connect")?);
            Some(Infobase {
                connect,
                folder: get("Folder").unwrap_or_else(|| "/".into()),
                version: get("Version").unwrap_or_default(),
                app: get("App").unwrap_or_else(|| "Auto".into()),
                params: get("AdditionalParameters").unwrap_or_default(),
                name,
            })
        })
        .collect()
}

/// The infobases in `path`, in file order. Sections without `Connect` are list folders.
/// A missing or unreadable file is an error.
pub fn parse_ibases(path: &Path) -> Result<Vec<Infobase>> {
    let text = read_1c_text(path).ok_or_else(|| format!("{}: файл не прочитан", path.display()))?;
    Ok(records(&text))
}

/// The list view of `path`; a missing file is an empty list.
pub fn infobases(path: &Path) -> Vec<ListedBase> {
    read_1c_text(path)
        .map(|t| records(&t).iter().map(Infobase::listed).collect())
        .unwrap_or_default()
}

/// Where 1C keeps the list for the current user.
pub fn default_ibases() -> PathBuf {
    if cfg!(windows) {
        dirs::config_dir()
            .unwrap_or_default()
            .join("1C")
            .join("1CEStart")
            .join("ibases.v8i")
    } else {
        dirs::home_dir()
            .unwrap_or_default()
            .join(".1C")
            .join("1cestart")
            .join("ibases.v8i")
    }
}

// ---------------------------------------------------------------- writing

/// The list as lines, and the line break it uses (CRLF for a new file, as 1C writes).
struct Raw {
    lines: Vec<String>,
    nl: &'static str,
}

fn read_raw(path: &Path) -> Raw {
    let text = read_1c_text(path).unwrap_or_default();
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Raw {
        nl: if text.contains("\r\n") || !text.contains('\n') {
            "\r\n"
        } else {
            "\n"
        },
        lines: text.lines().map(str::to_string).collect(),
    }
}

/// Reads the list, lets `f` change it and writes it back, holding [`fsutil::locked`] on `.ibases.v8i.lock`
/// the whole time: the list is re-read under the lock, so a change another of our processes (the window,
/// the CLI, the MCP server) made in between is never wiped out. The lock only orders our own processes:
/// 1C's launcher does not know it and may still rewrite the list at any moment, as it always could.
/// When `f` refuses, nothing is written.
fn change_raw(path: &Path, f: impl FnOnce(&mut Raw) -> Result<()>) -> Result<()> {
    fsutil::locked(path, || {
        let mut raw = read_raw(path);
        f(&mut raw)?;
        write_raw(path, &raw)
    })
    .map_err(|e| format!("{}: {e}", path.display()))?
}

/// Writes the list back (UTF-8 with a BOM, as 1C does) after copying the old one to `.bak`;
/// the new text goes to a temporary file of this process first ([`fsutil::write_atomic`]), then replaces
/// the list in one step. Call it only inside [`change_raw`].
fn write_raw(path: &Path, raw: &Raw) -> Result<()> {
    if path.exists() {
        let mut bak = path.as_os_str().to_owned();
        bak.push(".bak");
        std::fs::copy(path, PathBuf::from(bak)).map_err(|e| format!("резервная копия списка: {e}"))?;
    }
    let text = format!("\u{feff}{}{}", raw.lines.join(raw.nl), raw.nl);
    fsutil::write_atomic(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.contains(['[', ']', '\n', '\r']) {
        return Err(format!("недопустимое имя базы: {name:?}"));
    }
    Ok(())
}

fn section_range(lines: &[String], name: &str) -> Option<(usize, usize)> {
    let head = format!("[{name}]");
    let at = lines.iter().position(|l| l.trim() == head)?;
    let end = (at + 1..lines.len())
        .find(|&i| lines[i].trim_start().starts_with('['))
        .unwrap_or(lines.len());
    Some((at, end))
}

/// Adds a section (`create`) or updates keys in an existing one ("" removes a key).
/// Other lines stay byte for byte; the previous file is kept as `ibases.v8i.bak`.
pub fn save_infobase(path: &Path, name: &str, fields: &[(&str, &str)], create: bool) -> Result<()> {
    if std::iter::once(name)
        .chain(fields.iter().map(|(_, v)| *v))
        .any(|v| v.contains(['\n', '\r']))
    {
        return Err("перевод строки в значении недопустим".into());
    }
    check_name(name)?;
    change_raw(path, |raw| {
        match (create, section_range(&raw.lines, name)) {
            (true, Some(_)) => return Err(format!("база «{name}» уже есть в списке")),
            (false, None) => return Err(format!("базы «{name}» нет в списке")),
            (true, None) => {
                raw.lines.push(format!("[{name}]"));
                raw.lines.push(format!("ID={}", uuid::Uuid::new_v4()));
                raw.lines.extend(
                    fields
                        .iter()
                        .filter(|(_, v)| !v.is_empty())
                        .map(|(k, v)| format!("{k}={v}")),
                );
            }
            (false, Some((at, end))) => {
                let start = at + 1;
                let mut sec: Vec<String> = raw.lines[start..end].to_vec();
                for (k, v) in fields {
                    sec.retain(|l| !l.split('=').next().is_some_and(|key| key.trim().eq_ignore_ascii_case(k)));
                    if !v.is_empty() {
                        sec.push(format!("{k}={v}"));
                    }
                }
                raw.lines.splice(start..end, sec);
            }
        }
        Ok(())
    })
}

/// Adds an existing base to the list with 1C's usual keys (the base itself is not created or touched).
pub fn add_infobase(path: &Path, name: &str, connect: &str, folder: &str) -> Result<()> {
    let name = name.trim();
    check_name(name)?;
    no_quote("Группа", folder)?;
    if folder.contains(['\n', '\r']) || connect.contains(['\n', '\r']) {
        return Err("перевод строки в значении недопустим".into());
    }
    let folder = if folder.trim().is_empty() { "/" } else { folder.trim() };
    save_infobase(
        path,
        name,
        &[
            ("Connect", connect),
            ("Folder", folder),
            ("OrderInList", "0"),
            ("External", "0"),
            ("App", "Auto"),
            ("WA", "1"),
        ],
        true,
    )
}

/// Removes a base from the list only: its files stay where they are.
pub fn remove_infobase(path: &Path, name: &str) -> Result<()> {
    change_raw(path, |raw| {
        let (at, end) = section_range(&raw.lines, name).ok_or_else(|| format!("базы «{name}» нет в списке"))?;
        raw.lines.drain(at..end);
        Ok(())
    })
}

/// Where a base is: what the edit form changes in `Connect=` (other keys of it, `Usr`/`Pwd` too, stay as they are).
#[derive(Clone, Debug, PartialEq)]
pub enum Location {
    File(String),
    Server(String, String),
    Web(String),
}

/// The properties of a base the window edits. `name` renames the section.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseEdit {
    pub name: String,
    pub folder: String,
    /// None keeps `Connect=` as it is.
    pub location: Option<Location>,
    pub version: String,
    /// Auto, ThinClient, ThickClient or WebClient.
    pub app: String,
    pub params: String,
}

const APPS: [&str; 4] = ["Auto", "ThinClient", "ThickClient", "WebClient"];

/// `Connect=` with the location replaced: the other pairs are kept as written (the password is not parsed,
/// only carried over).
fn new_connect(old: &str, loc: &Location) -> Result<String> {
    let mut out = match loc {
        Location::File(f) => {
            no_quote("File", f.trim())?;
            if f.trim().is_empty() {
                return Err("укажите каталог файловой базы".into());
            }
            format!(r#"File="{}";"#, f.trim())
        }
        Location::Server(s, r) => {
            if s.trim().is_empty() || r.trim().is_empty() {
                return Err("укажите сервер и имя базы на сервере".into());
            }
            no_quote("Srvr", s.trim())?;
            no_quote("Ref", r.trim())?;
            format!(r#"Srvr="{}";Ref="{}";"#, s.trim(), r.trim())
        }
        Location::Web(u) => {
            if u.trim().is_empty() {
                return Err("укажите адрес веб-базы".into());
            }
            no_quote("ws", u.trim())?;
            format!(r#"ws="{}";"#, u.trim())
        }
    };
    for (k, v) in connect_pairs(old) {
        if matches!(canonical_key(&k).as_str(), "File" | "Srvr" | "Ref" | "ws") {
            continue;
        }
        out.push_str(&format!(r#"{k}="{}";"#, v.replace('"', "\"\"")));
    }
    Ok(out)
}

/// Changes a base's properties in the list (and its name: the section is renamed in place).
/// Lines not edited stay byte for byte; the previous file is kept as `ibases.v8i.bak`.
pub fn edit_infobase(path: &Path, name: &str, e: &BaseEdit) -> Result<()> {
    let new_name = e.name.trim();
    check_name(new_name)?;
    no_quote("Группа", &e.folder)?;
    for v in [&e.folder, &e.version, &e.app, &e.params] {
        if v.contains(['\n', '\r']) {
            return Err("перевод строки в значении недопустим".into());
        }
    }
    if !e.app.is_empty() && !APPS.contains(&e.app.as_str()) {
        return Err(format!("клиент {:?}: нужен один из {}", e.app, APPS.join(", ")));
    }
    if !e.version.trim().is_empty() && !e.version.trim().chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(format!("версия платформы {:?}: нужна маска вида 8.3 или 8.3.24", e.version.trim()));
    }
    change_raw(path, |raw| {
        let (at, end) = section_range(&raw.lines, name).ok_or_else(|| format!("базы «{name}» нет в списке"))?;
        if new_name != name && section_range(&raw.lines, new_name).is_some() {
            return Err(format!("база «{new_name}» уже есть в списке"));
        }
        let mut sec: Vec<String> = raw.lines[at + 1..end].to_vec();
        let key_of = |l: &str| l.split('=').next().unwrap_or("").trim().to_lowercase();
        if let Some(loc) = &e.location {
            let i = sec.iter().position(|l| key_of(l) == "connect").ok_or("у базы нет строки Connect")?;
            let old = sec[i].split_once('=').map(|x| x.1).unwrap_or("").to_string();
            sec[i] = format!("Connect={}", new_connect(&old, loc)?);
        }
        let folder = if e.folder.trim().is_empty() { "/".to_string() } else { e.folder.trim().to_string() };
        let folder = if folder.starts_with('/') { folder } else { format!("/{folder}") };
        for (k, v) in [("Folder", folder.as_str()), ("Version", e.version.trim()), ("App", e.app.trim()), ("AdditionalParameters", e.params.trim())] {
            let lk = k.to_lowercase();
            match sec.iter().position(|l| key_of(l) == lk) {
                Some(i) if v.is_empty() => {
                    sec.remove(i);
                }
                Some(i) => sec[i] = format!("{k}={v}"),
                None if !v.is_empty() => sec.push(format!("{k}={v}")),
                None => {}
            }
        }
        raw.lines[at] = format!("[{new_name}]");
        raw.lines.splice(at + 1..end, sec);
        Ok(())
    })
}

/// 1C's quoted value syntax cannot carry a quote inside a value.
pub(crate) fn no_quote(flag: &str, value: &str) -> Result<()> {
    if value.contains('"') {
        return Err(format!("{flag}: кавычка в значении недопустима: {value:?}"));
    }
    Ok(())
}

/// The `Connect=` value for a file base (`file`) or a server base (`server` + `reference`).
/// The folder is not checked: 1C_Launcher creates new bases there.
pub fn connect_string(file: &str, server: &str, reference: &str) -> Result<String> {
    let (file, server, reference) = (file.trim(), server.trim(), reference.trim());
    if !file.is_empty() {
        no_quote("File", file)?;
        return Ok(format!(r#"File="{file}";"#));
    }
    if !server.is_empty() && !reference.is_empty() {
        no_quote("Srvr", server)?;
        no_quote("Ref", reference)?;
        return Ok(format!(r#"Srvr="{server}";Ref="{reference}";"#));
    }
    Err("укажите каталог файловой базы или сервер и имя базы".into())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const IBASES: &str = "\u{feff}[Ish papkasi]\nFolder=/\nExternal=0\n[Buxgalteriya]\nID=1b2c\nConnect=File=\"C:\\Bases\\Buh\";\nFolder=/Ish\nVersion=8.3\n[Savdo server]\nConnect=Srvr=\"srv01:1541\";Ref=\"trade\";\nVersion=8.3.24\n[Yangi]\nConnect=File=\"/home/u/bases/new\";\nVersion=8.5.1.1150\n";

    #[test]
    fn edit_renames_and_keeps_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("ibases.v8i");
        std::fs::write(&f, "\u{feff}[A]\r\nID=1\r\nConnect=File=\"/a\";Usr=\"Ivan\";Pwd=\"s3\"\"c\";\r\nFolder=/\r\nOrderInList=7\r\nVersion=8.3\r\n[B]\r\nConnect=File=\"/b\";\r\n").unwrap();
        let e = BaseEdit {
            name: "A2".into(),
            folder: "Склад".into(),
            location: Some(Location::Server("srv:1541".into(), "trade".into())),
            version: String::new(),
            app: "ThinClient".into(),
            params: "/L ru".into(),
        };
        edit_infobase(&f, "A", &e).unwrap();
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains("[A2]\r\nID=1\r\nConnect=Srvr=\"srv:1541\";Ref=\"trade\";Usr=\"Ivan\";Pwd=\"s3\"\"c\";\r\nFolder=/Склад\r\nOrderInList=7\r\nApp=ThinClient\r\nAdditionalParameters=/L ru\r\n[B]"), "{text}");
        assert!(!text.contains("Version="));
        assert!(tmp.path().join("ibases.v8i.bak").exists());
        let b = parse_ibases(&f).unwrap();
        assert_eq!((b[0].name.as_str(), b[0].kind(), b[0].app.as_str()), ("A2", "server", "ThinClient"));
        // a taken name, a bad version, a quote
        let mut bad = e.clone();
        bad.name = "B".into();
        assert!(edit_infobase(&f, "A2", &bad).unwrap_err().contains("уже есть"));
        let mut bad = e.clone();
        bad.version = "восемь".into();
        assert!(edit_infobase(&f, "A2", &bad).is_err());
        let mut bad = e.clone();
        bad.location = Some(Location::File("/x\"y".into()));
        assert!(edit_infobase(&f, "A2", &bad).is_err());
        assert!(edit_infobase(&f, "нет", &e).is_err());
    }

    pub(crate) fn write_ibases(dir: &Path) -> PathBuf {
        let p = dir.join("ibases.v8i");
        std::fs::write(&p, IBASES).unwrap();
        p
    }

    // from 1C_Launcher
    #[test]
    fn parses_bases_and_skips_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let bases = parse_ibases(&write_ibases(tmp.path())).unwrap();
        let names: Vec<&str> = bases.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["Buxgalteriya", "Savdo server", "Yangi"]);
        assert_eq!(bases[0].connect["File"], r"C:\Bases\Buh");
        assert_eq!(bases[0].folder, "/Ish");
        assert_eq!(bases[1].connect["Srvr"], "srv01:1541");
        assert_eq!(bases[1].connect["Ref"], "trade");
        assert_eq!(bases[2].version, "8.5.1.1150");
    }

    // from 1C_Launcher
    #[test]
    fn save_updates_in_place_and_creates() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("ibases.v8i");
        std::fs::write(&f, "\u{feff}[A]\r\nConnect=File=\"/a\";\r\nVersion=8.3\r\nOrderInList=1\r\n[B]\r\nConnect=File=\"/b\";\r\n").unwrap();
        save_infobase(
            &f,
            "A",
            &[
                ("Version", ""),
                ("App", "ThinClient"),
                ("AdditionalParameters", "/L ru"),
            ],
            false,
        )
        .unwrap();
        let bases = parse_ibases(&f).unwrap();
        assert_eq!(
            (
                bases[0].version.as_str(),
                bases[0].app.as_str(),
                bases[0].params.as_str()
            ),
            ("", "ThinClient", "/L ru")
        );
        assert_eq!(bases[1].connect["File"], "/b");
        let raw = std::fs::read(&f).unwrap();
        assert!(raw.starts_with(b"\xef\xbb\xbf"));
        assert!(
            String::from_utf8_lossy(&raw).contains("OrderInList=1\r\n"),
            "untouched lines and CRLF kept"
        );
        assert!(
            std::fs::read_to_string(tmp.path().join("ibases.v8i.bak"))
                .unwrap()
                .contains("Version=8.3")
        );

        save_infobase(
            &f,
            "New",
            &[("Connect", r#"File="/n";"#), ("Folder", "/x")],
            true,
        )
        .unwrap();
        assert_eq!(parse_ibases(&f).unwrap()[2].folder, "/x");
        assert!(
            save_infobase(&f, "New", &[], true).is_err(),
            "already exists"
        );
        assert!(save_infobase(&f, "Missing", &[], false).is_err());
        assert!(save_infobase(&f, "A", &[("Version", "8.3\n[Evil]")], false).is_err());
        assert!(save_infobase(&f, "[x]", &[], true).is_err());
    }

    // from 1C_Launcher
    #[test]
    fn connect_strings() {
        assert_eq!(connect_string("/b", "", "").unwrap(), r#"File="/b";"#);
        assert_eq!(
            connect_string("", "srv", "trade").unwrap(),
            r#"Srvr="srv";Ref="trade";"#
        );
        assert!(connect_string("", "srv", "").is_err());
        assert!(connect_string(r#"a"b"#, "", "").is_err());
    }

    // from 1C_Loader (workspace.rs)
    #[test]
    fn reads_list_without_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("buh");
        std::fs::create_dir(&base).unwrap();
        let list = tmp.path().join("ibases.v8i");
        let text = format!(
            "\u{feff}[Группа]\r\nFolder=/\r\n[Бухгалтерия]\r\nConnect=File=\"{}\";\r\nFolder=/Работа\r\nVersion=8.3\r\n[Торговля]\r\nConnect=Srvr=\"srv01:1541\";Ref=\"trade\";Usr=\"admin\";Pwd=\"secret\";\r\n[Веб]\r\nConnect=ws=\"https://h/base\";\r\n[Пропала]\r\nConnect=File=\"{}\";\r\n",
            base.display(),
            tmp.path().join("gone").display()
        );
        std::fs::write(&list, text).unwrap();
        let v = infobases(&list);
        assert_eq!(v.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Бухгалтерия", "Торговля", "Веб", "Пропала"]);
        assert_eq!((v[0].kind.as_str(), v[0].folder.as_str(), v[0].version.as_str(), v[0].exists), ("file", "/Работа", "8.3", true));
        assert_eq!((v[1].kind.as_str(), v[1].location.as_str()), ("server", "srv01:1541\\trade"));
        assert!(!serde_json::to_string(&v).unwrap().contains("secret"), "passwords never leave the module");
        assert_eq!(v[2].kind, "web");
        assert!(!v[3].exists);
        // merged: the full record never holds the password either
        let full = parse_ibases(&list).unwrap();
        assert!(!format!("{full:?}").contains("secret"));
        assert_eq!(full[1].connect["Usr"], "admin");
    }

    // from 1C_Loader (workspace.rs)
    #[test]
    fn add_and_remove_only_edit_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        std::fs::create_dir(&base).unwrap();
        std::fs::write(base.join("1Cv8.1CD"), b"data").unwrap();
        let list = tmp.path().join("1cestart/ibases.v8i");
        add_infobase(&list, "Первая", &connect_string(base.to_str().unwrap(), "", "").unwrap(), "/Тест").unwrap();
        add_infobase(&list, "Вторая", &connect_string("", "srv01", "trade").unwrap(), "").unwrap();
        assert!(add_infobase(&list, "Первая", "File=\"x\";", "").unwrap_err().contains("уже есть"));
        assert!(add_infobase(&list, "a]b", "File=\"x\";", "").is_err());
        let raw = std::fs::read(&list).unwrap();
        assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]) && String::from_utf8_lossy(&raw).contains("\r\n"));
        let v = infobases(&list);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].folder.as_str(), v[1].location.as_str()), ("/Тест", "srv01\\trade"));

        remove_infobase(&list, "Первая").unwrap();
        assert_eq!(infobases(&list).iter().map(|b| b.name.clone()).collect::<Vec<_>>(), ["Вторая"]);
        assert!(base.join("1Cv8.1CD").is_file(), "the base itself stays");
        assert!(list.with_extension("v8i.bak").is_file(), "previous list is kept");
        assert!(remove_infobase(&list, "Первая").is_err());
    }

    // new: the two readers agreed on these, one parser now
    #[test]
    fn doubled_quotes_utf16_and_key_case() {
        let tmp = tempfile::tempdir().unwrap();
        let f = tmp.path().join("ibases.v8i");
        let text = "[Q]\r\nconnect=file=\"/a \"\"b\"\"\";\r\n[S]\r\nConnect=srvr=\"s\";ref=\"r\";\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&f, bytes).unwrap();
        let b = parse_ibases(&f).unwrap();
        assert_eq!(b[0].connect["File"], "/a \"b\"");
        assert_eq!((b[1].kind(), b[1].location().as_str()), ("server", "s\\r"));
        assert!(parse_ibases(&tmp.path().join("none")).is_err());
        assert!(infobases(&tmp.path().join("none")).is_empty());
    }
}
