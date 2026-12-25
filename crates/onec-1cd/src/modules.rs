//! Modules (code) of the stored configuration.
//!
//! In CONFIG a module is the file `<object uuid>.<n>`: a v8 container whose entry `text` holds the module text
//! (UTF-8); a form's file holds the entries `form` and `module`. The file `root` names the configuration
//! object, whose description lists the objects of each class as `{class uuid, count, uuid…}`; an object's
//! description lists its forms and commands the same way. The number `<n>` says which module of the object it is:
//! it depends on the class (`.0` object module of a catalog, `.3` its manager module…).
use crate::brace::{self, Node};
use crate::config::{self, StoredFile};
use crate::db::Db;
use crate::names::NameMap;
use crate::{Cancelled, Progress};
use anyhow::{bail, Result};
use std::collections::HashMap;

/// One module of the configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Class in Russian, plural, as in the Designer: «Справочники». «Конфигурация» for its own modules.
    pub class: String,
    /// The object: «Номенклатура».
    pub object: String,
    /// What it is: «Модуль объекта», «Форма ФормаЭлемента».
    pub kind: String,
    /// The CONFIG file and the container entry with the text.
    pub file: String,
    pub entry: String,
    /// The CONFIG file with the description of the object the module belongs to (the configuration's for its
    /// own modules).
    pub owner: String,
}

impl Module {
    /// «Справочники.Номенклатура.Модуль объекта»
    pub fn title(&self) -> String {
        if self.object.is_empty() {
            format!("{}.{}", self.class, self.kind)
        } else {
            format!("{}.{}.{}", self.class, self.object, self.kind)
        }
    }

    /// Where the module goes in an export: «Справочники/Номенклатура/МодульОбъекта.bsl»,
    /// «Справочники/Номенклатура/Формы/ФормаЭлемента.bsl», «ОбщиеМодули/ОбщегоНазначения.bsl».
    pub fn path(&self) -> std::path::PathBuf {
        let clean = |s: &str| -> String {
            s.chars()
                .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
                .collect()
        };
        // «Модуль объекта» -> «МодульОбъекта»
        let camel = |s: &str| -> String {
            s.split_whitespace()
                .map(|w| {
                    let mut c = w.chars();
                    c.next()
                        .map(|f| f.to_uppercase().chain(c).collect::<String>())
                        .unwrap_or_default()
                })
                .collect()
        };
        let mut p = std::path::PathBuf::from(clean(&self.class));
        if !self.object.is_empty() {
            p.push(clean(&self.object));
        }
        let name = if let Some(f) = self.kind.strip_prefix("Форма ") {
            p.push("Формы");
            clean(f)
        } else if let Some(c) = self.kind.strip_prefix("Команда ") {
            p.push("Команды");
            clean(c)
        } else if self.class == "ОбщиеМодули"
            || self.class == "ОбщиеФормы"
            || self.class == "ОбщиеКоманды"
        {
            // a common module is one file named after the module
            let o = p
                .file_name()
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_default();
            p.pop();
            o
        } else {
            clean(&camel(&self.kind))
        };
        p.push(format!("{name}.bsl"));
        p
    }
}

/// Classes of metadata by the uuid of their list in a description.
pub fn class_name(uuid: &str) -> Option<&'static str> {
    Some(match uuid {
        "0fe48980-252d-11d6-a3c7-0050bae0a776" => "ОбщиеМодули",
        "07ee8426-87f1-11d5-b99c-0050bae0a95d" => "ОбщиеФормы",
        "2f1a5187-fb0e-4b05-9489-dc5dd6412348" => "ОбщиеКоманды",
        "0fffc09c-8f4c-47cc-b41c-8d5c5a221d79" => "HTTPСервисы",
        "8657032e-7740-4e1d-a3ba-5dd6e8afb78f" => "WebСервисы",
        "46b4cd97-fd13-4eaa-aba2-3bddd7699218" => "ХранилищаНастроек",
        "cf4abea6-37b2-11d4-940f-008048da11f9" => "Справочники",
        "061d872a-5787-460e-95ac-ed74ea3a3e84" => "Документы",
        "4612bd75-71b7-4a5c-8cc5-2b0b65f9fa0d" => "ЖурналыДокументов",
        "f6a80749-5ad7-400b-8519-39dc5dff2542" => "Перечисления",
        "631b75a0-29e2-11d6-a3c7-0050bae0a776" => "Отчеты",
        "bf845118-327b-4682-b5c6-285d2a0eb296" => "Обработки",
        "82a1b659-b220-4d94-a9bd-14d757b95a48" => "ПланыВидовХарактеристик",
        "238e7e88-3c5f-48b2-8a3b-81ebbecb20ed" => "ПланыСчетов",
        "30b100d6-b29f-47ac-aec7-cb8ca8a54767" => "ПланыВидовРасчета",
        "13134201-f60b-11d5-a3c7-0050bae0a776" => "РегистрыСведений",
        "b64d9a40-1642-11d6-a3c7-0050bae0a776" => "РегистрыНакопления",
        "2deed9b8-0056-4ffe-a473-c20a6c32a0bc" => "РегистрыБухгалтерии",
        "f2de87a8-64e5-45eb-a22d-b3aedab050e7" => "РегистрыРасчета",
        "fcd3404e-1523-48ce-9bc0-ecdb822684a1" => "БизнесПроцессы",
        "3e63355c-1378-4953-be9b-1deb5fb6bec5" => "Задачи",
        "857c4a91-e5f4-4fac-86ec-787626f1c108" => "ПланыОбмена",
        "0195e80c-b157-11d4-9435-004095e12fc7" => "Константы",
        _ => return None,
    })
}

/// Which module of an object `.n` is, by class (checked on configurations of 8.3).
fn module_kind(class: &str, n: &str) -> String {
    let k = match (class, n) {
        ("ОбщиеМодули" | "HTTPСервисы" | "WebСервисы", "0") => "Модуль",
        ("ОбщиеКоманды", "2") => "Модуль команды",
        ("Справочники" | "ПланыСчетов" | "ПланыВидовРасчета", "0") => {
            "Модуль объекта"
        }
        ("Справочники" | "ПланыСчетов" | "ПланыВидовРасчета", "3") => {
            "Модуль менеджера"
        }
        ("Документы" | "Отчеты" | "Обработки", "0") => "Модуль объекта",
        ("Документы" | "Отчеты" | "Обработки", "2") => "Модуль менеджера",
        ("ПланыОбмена", "2") => "Модуль объекта",
        ("ПланыОбмена", "3") => "Модуль менеджера",
        (
            "РегистрыСведений" | "РегистрыНакопления" | "РегистрыБухгалтерии" | "РегистрыРасчета",
            "1",
        ) => "Модуль набора записей",
        (
            "РегистрыСведений" | "РегистрыНакопления" | "РегистрыБухгалтерии" | "РегистрыРасчета",
            "2",
        ) => "Модуль менеджера",
        ("ПланыВидовХарактеристик", "15") => "Модуль объекта",
        ("ПланыВидовХарактеристик", "16") => "Модуль менеджера",
        ("ЖурналыДокументов", "1") => "Модуль менеджера",
        ("Константы", "0") => "Модуль менеджера значения",
        ("Перечисления", "0") => "Модуль менеджера",
        ("БизнесПроцессы" | "Задачи", "6") => "Модуль объекта",
        ("БизнесПроцессы", "8") | ("Задачи", "7") => "Модуль менеджера",
        ("ХранилищаНастроек", "8") => "Модуль менеджера",
        _ => return format!("Модуль {n}"),
    };
    k.to_string()
}

pub(crate) fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.as_bytes()[8] == b'-' && s.as_bytes()[13] == b'-'
}

/// Lists `{uuid, count, uuid…}` in a description: (class uuid, object uuids).
fn lists(n: &Node, out: &mut Vec<(String, Vec<String>)>) {
    let l = n.list();
    if l.len() >= 3 {
        if let (Some(a), Some(b)) = (l[0].text(), l[1].text()) {
            if is_uuid(a)
                && b.parse::<usize>().is_ok_and(|c| l.len() == c + 2)
                && l[2..].iter().all(|x| x.text().is_some_and(is_uuid))
            {
                out.push((
                    a.to_string(),
                    l[2..]
                        .iter()
                        .map(|x| x.text().unwrap_or_default().to_string())
                        .collect(),
                ));
            }
        }
    }
    for x in l {
        lists(x, out);
    }
}

/// Every uuid named in a description.
fn uuids(n: &Node, out: &mut Vec<String>) {
    match n {
        Node::Atom(a) if is_uuid(a) => out.push(a.clone()),
        Node::List(l) => l.iter().for_each(|x| uuids(x, out)),
        _ => {}
    }
}

pub(crate) fn desc_lists(f: &StoredFile) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    if let Ok(n) = brace::parse(&brace::utf8_text(&f.inflated())) {
        lists(&n, &mut out);
    }
    out
}

const END: u32 = 0x7fff_ffff;

/// Entries of a v8 container: (name, data). Entries are stored as-is (not deflated) inside module files.
pub fn container_entries(d: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    if d.len() < 16 + 31 || d[..4] != END.to_le_bytes() {
        bail!("не контейнер");
    }
    let doc = |mut addr: usize| -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut total = None;
        let mut seen = std::collections::HashSet::new();
        while addr != END as usize {
            if !seen.insert(addr) || addr + 31 > d.len() {
                bail!("блоки контейнера идут по кругу или за концом данных");
            }
            let h = std::str::from_utf8(&d[addr + 2..addr + 29]).unwrap_or("");
            let mut it = h.split(' ').map(|x| usize::from_str_radix(x, 16));
            let (Some(Ok(len)), Some(Ok(block)), Some(Ok(next))) =
                (it.next(), it.next(), it.next())
            else {
                bail!("заголовок блока контейнера не читается");
            };
            // the length is that of the whole document: never more than the data there is
            let total = *total.get_or_insert(len.min(d.len()));
            let take = block.min(total - out.len()).min(d.len() - addr - 31);
            out.extend_from_slice(&d[addr + 31..addr + 31 + take]);
            if out.len() >= total {
                break;
            }
            addr = next;
        }
        Ok(out)
    };
    let toc = doc(16)?;
    let mut out = Vec::new();
    for c in toc.as_chunks::<12>().0 {
        let ha = u32::from_le_bytes(c[0..4].try_into().unwrap());
        let da = u32::from_le_bytes(c[4..8].try_into().unwrap());
        if ha == 0 && da == 0 {
            break;
        }
        let h = doc(ha as usize)?;
        if h.len() < 20 {
            continue;
        }
        let name: Vec<u16> = h[20..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&u| u != 0)
            .collect();
        out.push((String::from_utf16_lossy(&name), doc(da as usize)?));
    }
    Ok(out)
}

/// The module text of a file: a container (`text`, or `module` of an ordinary form; a nested container is
/// opened), or the description of a managed form `{N,{form},"module text",…}`. The first result is `form` for
/// a form.
fn module_text(d: &[u8]) -> Option<(String, String)> {
    if !d.starts_with(&END.to_le_bytes()) {
        let t = brace::utf8_text(d);
        if !t.trim_start().starts_with('{') {
            return None;
        }
        let n = brace::parse(&t).ok()?;
        let l = n.list();
        return match (l.first(), l.get(1), l.get(2)) {
            (Some(Node::Atom(_)), Some(Node::List(_)), Some(Node::Str(m))) => {
                Some(("form".into(), m.clone()))
            }
            _ => None,
        };
    }
    for (name, data) in container_entries(d).ok()? {
        if name == "text" || name == "module" {
            if data.starts_with(&END.to_le_bytes()) {
                if let Some((_, t)) = module_text(&data) {
                    return Some((name, t));
                }
                continue;
            }
            let data = config::inflate(&data)
                .filter(|x| !x.is_empty())
                .unwrap_or(data);
            let name = if name == "module" {
                "form".to_string()
            } else {
                name
            };
            return Some((name, brace::utf8_text(&data)));
        }
    }
    None
}

/// Every module of the configuration in `table` (CONFIG or CONFIGSAVE), sorted by class and object.
pub fn list(db: &Db, table: &str, names: &NameMap, p: &dyn Progress) -> Result<Vec<Module>> {
    let Some(root) = config::read_file(db, table, "root")? else {
        bail!("в {table} нет конфигурации (файла root): база пустая или конфигурация не загружена")
    };
    let mut root_lists = Vec::new();
    if let Ok(n) = brace::parse(&brace::utf8_text(&root.inflated())) {
        lists(&n, &mut root_lists);
    }
    let conf = brace::utf8_text(&root.inflated())
        .split(',')
        .map(|s| s.trim().to_string())
        .find(|s| is_uuid(s))
        .unwrap_or_default();
    let Some(conf_file) = config::read_file(db, table, &conf)? else {
        bail!("в {table} нет описания конфигурации")
    };
    // top objects: uuid -> class
    let mut owner: HashMap<String, (String, String)> = HashMap::new();
    for (class, objs) in desc_lists(&conf_file) {
        if let Some(c) = class_name(&class) {
            for o in objs {
                owner.insert(o, (c.to_string(), String::new()));
            }
        }
    }
    if !p.step(1, 4) {
        return Err(Cancelled.into());
    }
    // forms and commands of objects: their uuids are listed in the object's description
    let tops: std::collections::HashSet<String> = owner.keys().cloned().collect();
    let descs = config::read_files_filtered(db, table, |n| tops.contains(n), p)?;
    for d in &descs {
        let Some((class, _)) = owner.get(&d.name).cloned() else {
            continue;
        };
        for (_, kids) in desc_lists(d) {
            for k in kids {
                owner
                    .entry(k)
                    .or_insert_with(|| (class.clone(), d.name.clone()));
            }
        }
    }
    // commands of objects sit deeper in the description (`{2,<uuid>,…}` inside the list of commands): any other
    // uuid named there belongs to the object; only those with a module file become modules
    for d in &descs {
        let Some((class, _)) = owner.get(&d.name).cloned() else {
            continue;
        };
        if let Ok(n) = brace::parse(&brace::utf8_text(&d.inflated())) {
            let mut all = Vec::new();
            uuids(&n, &mut all);
            for k in all {
                owner
                    .entry(k)
                    .or_insert_with(|| (class.clone(), d.name.clone()));
            }
        }
    }
    if !p.step(2, 4) {
        return Err(Cancelled.into());
    }
    // module files: `<uuid>.<n>` of a known object, or of the configuration itself
    let wanted = |n: &str| {
        n.split_once('.').is_some_and(|(u, s)| {
            s.chars().all(|c| c.is_ascii_digit()) && (u == conf || owner.contains_key(u))
        })
    };
    let files = config::read_files_filtered(db, table, wanted, p)?;
    let name_of = |u: &str| names.names.get(u).cloned().unwrap_or_else(|| u.to_string());
    let mut out = Vec::new();
    for f in files.iter().filter(|f| !f.data.is_empty()) {
        let Some((u, n)) = f.name.split_once('.') else {
            continue;
        };
        let Some((entry, _)) = module_text(&f.inflated()) else {
            continue;
        };
        let m = if u == conf {
            Module {
                class: "Конфигурация".into(),
                object: String::new(),
                kind: conf_module(n),
                file: f.name.clone(),
                entry,
                owner: conf.clone(),
            }
        } else {
            let (class, parent) = owner[u].clone();
            if parent.is_empty() {
                let kind = if entry == "form" {
                    "Модуль формы".to_string()
                } else {
                    module_kind(&class, n)
                };
                Module {
                    class: class.clone(),
                    object: name_of(u),
                    kind,
                    file: f.name.clone(),
                    entry,
                    owner: u.to_string(),
                }
            } else {
                let what = if entry == "form" {
                    "Форма"
                } else {
                    "Команда"
                };
                Module {
                    class,
                    object: name_of(&parent),
                    kind: format!("{what} {}", name_of(u)),
                    file: f.name.clone(),
                    entry,
                    owner: parent.clone(),
                }
            }
        };
        out.push(m);
    }
    out.sort_by(|a, b| (&a.class, &a.object, &a.kind).cmp(&(&b.class, &b.object, &b.kind)));
    p.step(4, 4);
    Ok(out)
}

/// Modules of the configuration object.
fn conf_module(n: &str) -> String {
    match n {
        "0" => "МодульОбычногоПриложения",
        "6" => "МодульУправляемогоПриложения",
        "7" => "МодульСеанса",
        "5" => "МодульВнешнегоСоединения",
        _ => return format!("Модуль {n}"),
    }
    .to_string()
}

/// studio: the text is a uuid (sources share the check with the descriptions).
pub(crate) fn is_uuid_text(s: &str) -> bool {
    is_uuid(s)
}

/// The text of a module.
pub fn text(db: &Db, table: &str, m: &Module) -> Result<String> {
    if m.entry == crate::sources::FILE_ENTRY {
        return crate::sources::read_text(&m.file);
    }
    let Some(f) = config::read_file(db, table, &m.file)? else {
        bail!("нет файла {}", m.file)
    };
    module_text(&f.inflated())
        .map(|x| x.1)
        .ok_or_else(|| anyhow::anyhow!("в файле {} нет текста модуля", m.file))
}

/// Writes every module to `dir` in folders by class and object (see [`Module::path`]), UTF-8 with BOM as the
/// Designer saves.
/// Returns the number of files.
pub fn export_all(
    db: &Db,
    table: &str,
    mods: &[Module],
    dir: &std::path::Path,
    p: &dyn Progress,
) -> Result<usize> {
    std::fs::create_dir_all(dir)?;
    let set: std::collections::HashSet<&str> = mods.iter().map(|m| m.file.as_str()).collect();
    let files = if db.is_sources() { Vec::new() } else { config::read_files_filtered(db, table, |n| set.contains(n), &crate::NoProgress)? };
    let by_name: HashMap<&str, &StoredFile> = files
        .iter()
        .filter(|f| !f.data.is_empty())
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut used: HashMap<String, usize> = HashMap::new();
    let mut n = 0;
    for (i, m) in mods.iter().enumerate() {
        if !p.step(i as u64, mods.len() as u64) {
            return Err(Cancelled.into());
        }
        let text = if m.entry == crate::sources::FILE_ENTRY {
            crate::sources::read_text(&m.file).ok()
        } else {
            by_name.get(m.file.as_str()).and_then(|f| module_text(&f.inflated())).map(|x| x.1)
        };
        let Some(text) = text else {
            continue;
        };
        let mut path = dir.join(m.path());
        let k = used.entry(path.to_string_lossy().to_string()).or_insert(0);
        *k += 1;
        if *k > 1 {
            path.set_extension(format!("{k}.bsl"));
        }
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&path, [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat())?;
        n += 1;
    }
    p.step(mods.len() as u64, mods.len() as u64);
    Ok(n)
}

/// Calls `each(index, text)` for every module of `mods` whose text is there; reads CONFIG once.
pub fn each_text(
    db: &Db,
    table: &str,
    mods: &[Module],
    p: &dyn Progress,
    mut each: impl FnMut(usize, &str),
) -> Result<()> {
    let set: std::collections::HashSet<&str> = mods.iter().map(|m| m.file.as_str()).collect();
    let files = if db.is_sources() { Vec::new() } else { config::read_files_filtered(db, table, |n| set.contains(n), &crate::NoProgress)? };
    let by_name: HashMap<&str, &StoredFile> = files
        .iter()
        .filter(|f| !f.data.is_empty())
        .map(|f| (f.name.as_str(), f))
        .collect();
    for (i, m) in mods.iter().enumerate() {
        if i % 64 == 0 && !p.step(i as u64, mods.len() as u64) {
            return Err(Cancelled.into());
        }
        if m.entry == crate::sources::FILE_ENTRY {
            if let Ok(text) = crate::sources::read_text(&m.file) {
                each(i, &text);
            }
        } else if let Some((_, text)) = by_name.get(m.file.as_str()).and_then(|f| module_text(&f.inflated())) {
            each(i, &text);
        }
    }
    p.step(mods.len() as u64, mods.len() as u64);
    Ok(())
}

/// A procedure or function of a module: where it starts and whether it is exported.
#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub module: usize,
    pub name: String,
    pub line: usize,
    pub export: bool,
}

/// Every procedure and function of the configuration, to jump to a method by its name.
pub fn method_index(db: &Db, table: &str, mods: &[Module], p: &dyn Progress) -> Result<Vec<Method>> {
    let mut out = Vec::new();
    each_text(db, table, mods, p, |i, text| {
        let lines: Vec<&str> = text.lines().collect();
        for (name, line, export) in crate::bsl::methods(&lines) {
            out.push(Method { module: i, name, line, export });
        }
    })?;
    Ok(out)
}

/// A place where a word is used: the module, the line (from 0) and its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    pub module: usize,
    pub line: usize,
    pub text: String,
}

/// Lines of all modules where `name` is used as a word (outside strings and comments). `qualifier` keeps only
/// uses written as `qualifier.name`, and uses inside the module `home` without a qualifier.
pub fn find_uses(
    db: &Db,
    table: &str,
    mods: &[Module],
    name: &str,
    limit: usize,
    p: &dyn Progress,
) -> Result<(Vec<Use>, bool)> {
    let mut out = Vec::new();
    let low = name.to_lowercase();
    let mut more = false;
    each_text(db, table, mods, p, |i, text| {
        if more || !text.to_lowercase().contains(&low) {
            return;
        }
        let lines: Vec<&str> = text.lines().collect();
        let mut last = usize::MAX;
        for (n, _) in crate::bsl::uses(&lines, name) {
            if n == last {
                continue;
            }
            last = n;
            if out.len() >= limit {
                more = true;
                return;
            }
            out.push(Use { module: i, line: n, text: lines[n].trim().to_string() });
        }
    })?;
    Ok((out, more))
}

