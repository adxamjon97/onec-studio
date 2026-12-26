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
    module_probe(d, true).map(|(name, t)| (name, t.unwrap_or_default()))
}

/// Which entry of a file holds a module text (`form` for a form), as [`module_text`] says, without making the
/// text: the list of modules needs only that.
fn module_entry(d: &[u8]) -> Option<String> {
    module_probe(d, false).map(|x| x.0)
}

/// [`module_text`] and [`module_entry`] in one: the text is made only when `text` is set.
fn module_probe(d: &[u8], text: bool) -> Option<(String, Option<String>)> {
    if !d.starts_with(&END.to_le_bytes()) {
        let t = brace::utf8_text(d);
        if !t.trim_start().starts_with('{') {
            return None;
        }
        let raw = form_module(t.as_bytes())?;
        return Some((
            "form".into(),
            text.then(|| t[raw].replace("\"\"", "\"")),
        ));
    }
    for (name, data) in container_entries(d).ok()? {
        if name == "text" || name == "module" {
            if data.starts_with(&END.to_le_bytes()) {
                if let Some((_, t)) = module_probe(&data, text) {
                    return Some((name, t));
                }
                continue;
            }
            let t = text.then(|| {
                let data = config::inflate(&data)
                    .filter(|x| !x.is_empty())
                    .unwrap_or_else(|| data.clone());
                brace::utf8_text(&data)
            });
            let name = if name == "module" {
                "form".to_string()
            } else {
                name
            };
            return Some((name, t));
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    List,
    Str,
    Atom,
}

/// Skips spaces and a BOM, as [`brace::parse`] does.
fn skip_space(b: &[u8], i: &mut usize) {
    loop {
        while *i < b.len() && matches!(b[*i], b' ' | b'\r' | b'\n' | b'\t') {
            *i += 1;
        }
        if b[*i..].starts_with(b"\xEF\xBB\xBF") {
            *i += 3;
        } else {
            return;
        }
    }
}

/// Goes over one value of the brace format without building it (the same grammar as [`brace::parse`]):
/// its kind, None where `parse` fails. A string's raw text (quotes doubled) is `start..*i - 1`.
fn scan_value(b: &[u8], i: &mut usize) -> Option<Kind> {
    let mut depth = 0usize;
    let mut first = None;
    loop {
        skip_space(b, i);
        if *i >= b.len() {
            return None;
        }
        let k = match b[*i] {
            b'{' => {
                *i += 1;
                skip_space(b, i);
                if *i < b.len() && b[*i] == b'}' {
                    *i += 1;
                    Kind::List
                } else {
                    depth += 1;
                    first.get_or_insert(Kind::List);
                    continue;
                }
            }
            b'"' => {
                *i += 1;
                loop {
                    let j = b[*i..].iter().position(|&c| c == b'"')?;
                    *i += j + 1;
                    if b.get(*i) == Some(&b'"') {
                        *i += 1;
                    } else {
                        break;
                    }
                }
                Kind::Str
            }
            _ => {
                while *i < b.len() && b[*i] != b',' && b[*i] != b'}' {
                    *i += 1;
                }
                Kind::Atom
            }
        };
        first.get_or_insert(k);
        // the value is complete: close the lists it ends
        loop {
            if depth == 0 {
                return first;
            }
            skip_space(b, i);
            match b.get(*i) {
                Some(b',') => {
                    *i += 1;
                    break;
                }
                Some(b'}') => {
                    *i += 1;
                    depth -= 1;
                }
                _ => return None,
            }
        }
    }
}

/// A managed form `{N,{form},"module text",…}`: the raw text of the module string (quotes still doubled),
/// None where it is not one or the description does not parse.
fn form_module(b: &[u8]) -> Option<std::ops::Range<usize>> {
    let mut i = 0;
    skip_space(b, &mut i);
    if b.get(i) != Some(&b'{') {
        // not a list: no form (a damaged value is not one either)
        return None;
    }
    i += 1;
    skip_space(b, &mut i);
    if b.get(i) == Some(&b'}') {
        return None;
    }
    let mut kinds = [None; 3];
    let mut raw = 0..0;
    for n in 0usize.. {
        skip_space(b, &mut i);
        let st = i;
        let k = scan_value(b, &mut i)?;
        if let Some(slot) = kinds.get_mut(n) {
            *slot = Some(k);
        }
        if n == 2 && k == Kind::Str {
            // `st` is the opening quote, `i` is just past the closing one
            raw = st + 1..i - 1;
        }
        skip_space(b, &mut i);
        match b.get(i) {
            Some(b',') => i += 1,
            Some(b'}') => break,
            _ => return None,
        }
    }
    (kinds == [Some(Kind::Atom), Some(Kind::List), Some(Kind::Str)]).then_some(raw)
}

/// `f(i)` for every `i` of `0..n` on several threads, in order; `p` sees the count done and can cancel.
pub(crate) fn par_map<T: Send>(
    n: usize,
    p: &dyn Progress,
    f: impl Fn(usize) -> T + Sync,
) -> Result<Vec<T>> {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    const CHUNK: usize = 16;
    let threads = std::thread::available_parallelism()
        .map_or(4, |x| x.get())
        .min(8)
        .min(n.div_ceil(CHUNK))
        .max(1);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let work = || {
        let mut out = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            let st = next.fetch_add(CHUNK, Ordering::Relaxed);
            if st >= n {
                break;
            }
            let end = (st + CHUNK).min(n);
            for i in st..end {
                out.push((i, f(i)));
            }
            let d = done.fetch_add(end - st, Ordering::Relaxed) + end - st;
            if !p.step(d as u64, n as u64) {
                stop.store(true, Ordering::Relaxed);
            }
        }
        out
    };
    let parts: Vec<Vec<(usize, T)>> = if threads == 1 {
        vec![work()]
    } else {
        std::thread::scope(|s| {
            let hs: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            hs.into_iter()
                .map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        })
    };
    if stop.load(Ordering::Relaxed) {
        return Err(Cancelled.into());
    }
    let mut all: Vec<Option<T>> = (0..n).map(|_| None).collect();
    for (i, t) in parts.into_iter().flatten() {
        all[i] = Some(t);
    }
    Ok(all.into_iter().map(|t| t.expect("every index is done")).collect())
}

/// Every module of the configuration in `table` (CONFIG or CONFIGSAVE), sorted by class and object.
pub fn list(db: &Db, table: &str, names: &NameMap, p: &dyn Progress) -> Result<Vec<Module>> {
    let mut out = list_unnamed(db, table, p)?;
    apply_names(&mut out, names);
    Ok(out)
}

/// The module list without the name map: objects, forms and commands are named by their uuid. It does not wait
/// for [`NameMap::build`]; [`apply_names`] later gives the very list [`list`] gives.
pub fn list_unnamed(db: &Db, table: &str, p: &dyn Progress) -> Result<Vec<Module>> {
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
    let files: Vec<&StoredFile> = files.iter().filter(|f| !f.data.is_empty()).collect();
    // only which entry holds the text: the texts themselves are read when a module is opened
    let entries = par_map(files.len(), p, |i| module_entry(&files[i].inflated()))?;
    let mut out = Vec::new();
    for (f, entry) in files.iter().zip(entries) {
        let Some((u, n)) = f.name.split_once('.') else {
            continue;
        };
        let Some(entry) = entry else {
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
                    object: u.to_string(),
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
                    object: parent.clone(),
                    kind: format!("{what} {u}"),
                    file: f.name.clone(),
                    entry,
                    owner: parent.clone(),
                }
            }
        };
        out.push(m);
    }
    sort(&mut out);
    p.step(4, 4);
    Ok(out)
}

/// The order of the list: class, object, what it is; the file only settles ties.
fn key(m: &Module) -> (&str, &str, &str, &str) {
    (&m.class, &m.object, &m.kind, &m.file)
}

fn sort(mods: &mut [Module]) {
    mods.sort_by(|a, b| key(a).cmp(&key(b)));
}

/// Names the objects, forms and commands of a list from [`list_unnamed`] (a uuid without a name stays) and sorts
/// it again. Returns where each module went: `moved[old] = new`.
pub fn apply_names(mods: &mut Vec<Module>, names: &NameMap) -> Vec<usize> {
    let name = |s: &mut String| {
        if let Some(n) = names.names.get(s.as_str()) {
            s.clone_from(n);
        }
    };
    for m in mods.iter_mut() {
        name(&mut m.object);
        if let Some((what, u)) = m.kind.split_once(' ') {
            if (what == "Форма" || what == "Команда") && is_uuid(u) {
                let mut u = u.to_string();
                name(&mut u);
                m.kind = format!("{what} {u}");
            }
        }
    }
    let mut order: Vec<usize> = (0..mods.len()).collect();
    order.sort_by(|&a, &b| key(&mods[a]).cmp(&key(&mods[b])));
    let mut moved = vec![0; mods.len()];
    for (new, &old) in order.iter().enumerate() {
        moved[old] = new;
    }
    let mut old: Vec<Option<Module>> = std::mem::take(mods).into_iter().map(Some).collect();
    *mods = order.iter().map(|&i| old[i].take().expect("each index once")).collect();
    moved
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
    // texts are made on several threads a block at a time (not all of them in memory), written in order
    const BLOCK: usize = 512;
    for (b, block) in mods.chunks(BLOCK).enumerate() {
        if !p.step((b * BLOCK) as u64, mods.len() as u64) {
            return Err(Cancelled.into());
        }
        let texts = par_map(block.len(), &crate::NoProgress, |i| {
            let m = &block[i];
            if m.entry == crate::sources::FILE_ENTRY {
                crate::sources::read_text(&m.file).ok()
            } else {
                by_name.get(m.file.as_str()).and_then(|f| module_text(&f.inflated())).map(|x| x.1)
            }
        })?;
        for (m, text) in block.iter().zip(texts) {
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

/// `f(index, text)` for every module of `mods` whose text is there, on several threads; the results in the
/// order of `mods` (None where there is no text). Reads CONFIG once.
fn map_texts<T: Send>(
    db: &Db,
    table: &str,
    mods: &[Module],
    p: &dyn Progress,
    f: impl Fn(usize, &str) -> T + Sync,
) -> Result<Vec<Option<T>>> {
    let set: std::collections::HashSet<&str> = mods.iter().map(|m| m.file.as_str()).collect();
    let files = if db.is_sources() {
        Vec::new()
    } else {
        config::read_files_filtered(db, table, |n| set.contains(n), &crate::NoProgress)?
    };
    let by_name: HashMap<&str, &StoredFile> = files
        .iter()
        .filter(|f| !f.data.is_empty())
        .map(|f| (f.name.as_str(), f))
        .collect();
    par_map(mods.len(), p, |i| {
        let m = &mods[i];
        let text = if m.entry == crate::sources::FILE_ENTRY {
            crate::sources::read_text(&m.file).ok()
        } else {
            by_name
                .get(m.file.as_str())
                .and_then(|f| module_text(&f.inflated()))
                .map(|x| x.1)
        };
        text.map(|t| f(i, &t))
    })
}

/// Every procedure and function of the configuration, to jump to a method by its name.
pub fn method_index(db: &Db, table: &str, mods: &[Module], p: &dyn Progress) -> Result<Vec<Method>> {
    let per = map_texts(db, table, mods, p, |i, text| {
        let lines: Vec<&str> = text.lines().collect();
        crate::bsl::methods(&lines)
            .into_iter()
            .map(|(name, line, export)| Method { module: i, name, line, export })
            .collect::<Vec<_>>()
    })?;
    Ok(per.into_iter().flatten().flatten().collect())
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
    let low = name.to_lowercase();
    // the lines of each module (one per line), then the first `limit` of them in the order of `mods`
    let per = map_texts(db, table, mods, p, |i, text| {
        let mut found = Vec::new();
        if !text.to_lowercase().contains(&low) {
            return found;
        }
        let lines: Vec<&str> = text.lines().collect();
        let mut last = usize::MAX;
        for (n, _) in crate::bsl::uses(&lines, name) {
            if n == last {
                continue;
            }
            last = n;
            found.push(Use { module: i, line: n, text: lines[n].trim().to_string() });
            if found.len() > limit {
                break;
            }
        }
        found
    })?;
    let mut out = Vec::new();
    let mut more = false;
    for u in per.into_iter().flatten().flatten() {
        if out.len() >= limit {
            more = true;
            break;
        }
        out.push(u);
    }
    Ok((out, more))
}


#[cfg(test)]
mod tests {
    use super::*;

    /// How the text was found before: the whole description parsed into nodes.
    fn old_module_text(d: &[u8]) -> Option<(String, String)> {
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
                    if let Some((_, t)) = old_module_text(&data) {
                        return Some((name, t));
                    }
                    continue;
                }
                let data = config::inflate(&data).filter(|x| !x.is_empty()).unwrap_or(data);
                let name = if name == "module" { "form".to_string() } else { name };
                return Some((name, brace::utf8_text(&data)));
            }
        }
        None
    }

    fn container(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<StoredFile> = entries
            .iter()
            .map(|(n, d)| StoredFile {
                name: n.to_string(),
                created: [2026, 1, 1, 0, 0, 0],
                modified: [2026, 1, 1, 0, 0, 0],
                data: d.to_vec(),
            })
            .collect();
        let mut out = Vec::new();
        config::write_container(&mut out, &files).unwrap();
        out
    }

    fn same(d: &[u8]) {
        let old = old_module_text(d);
        assert_eq!(module_text(d), old, "{:?}", String::from_utf8_lossy(d));
        assert_eq!(module_entry(d), old.map(|x| x.0), "{:?}", String::from_utf8_lossy(d));
    }

    #[test]
    fn text_and_entry_without_nodes_equal_the_parsed_ones() {
        let forms = [
            "\u{feff}{4,{1,2},\"&НаКлиенте\r\nПроцедура А()\r\n\tСообщить(\"\"да\"\");\r\nКонецПроцедуры\",{0}}",
            "{4,{1,{2,\"x}\"\"{\",{}}},\"\",{0,{1}},abc}",
            " \r\n{4 , { } , \"m\" }",
            "\u{feff}\u{feff}{4,{},\"m\"}",
            "{4,{},\"m\"",
            "{4,{},\"m\",}",
            "{4,{},\"m\",{1,}",
            "{4,{},m}",
            "{{},{},\"m\"}",
            "{4,\"s\",\"m\"}",
            "{4,{}}",
            "{}",
            "{",
            "{4,{},\"m",
            "{4,{},\"m\"\"}",
            "{4,{},\"m\"}trailing",
            "{a\"b,{x{y},\"m\"}",
            "\u{a0}{4,{},\"m\"}",
            "{4,{1,2}}{",
            "{5,1,\"ru\"}",
            "text",
            "",
        ];
        for f in forms {
            let b = f.as_bytes();
            same(b);
            // every cut of it, and a byte changed to each special one
            for i in 0..b.len() {
                same(&b[..i]);
                for c in *b"{},\" " {
                    let mut x = b.to_vec();
                    x[i] = c;
                    same(&x);
                }
            }
        }
        let text = "\u{feff}Процедура Б() Экспорт\r\nКонецПроцедуры".as_bytes();
        let deflated = {
            let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            std::io::Write::write_all(&mut e, text).unwrap();
            e.finish().unwrap()
        };
        let form = forms[0].as_bytes();
        let inner = container(&[("info", b"{1}"), ("text", text)]);
        let bad_inner = container(&[("info", b"{1}")]);
        for d in [
            container(&[("info", b"{3,1,0,\"\",0}"), ("text", text)]),
            container(&[("info", b"{1}"), ("text", &deflated)]),
            container(&[("form", b"{1}"), ("module", text)]),
            container(&[("module", &inner)]),
            container(&[("module", &bad_inner), ("text", text)]),
            container(&[("text", form)]),
            container(&[("text", &container(&[("text", form)]))]),
            container(&[("info", b"{1}")]),
            container(&[]),
        ] {
            same(&d);
        }
    }

    #[test]
    fn par_map_keeps_order_and_cancels() {
        let v = par_map(1000, &crate::NoProgress, |i| i * 2).unwrap();
        assert_eq!(v, (0..1000).map(|i| i * 2).collect::<Vec<_>>());
        assert!(par_map(0, &crate::NoProgress, |i| i).unwrap().is_empty());
        let p = crate::AtomicProgress::default();
        p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        let e = par_map(1000, &p, |i| i).unwrap_err();
        assert!(e.downcast_ref::<Cancelled>().is_some());
    }
}
