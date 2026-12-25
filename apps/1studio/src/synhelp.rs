//! The syntax helper of the 1C platform installed on this computer (`shcntx_ru.hbk`): types, their methods,
//! properties, events and constructors, and the global context, with syntax, parameters and descriptions.
//! «Редактор» uses it for completion, hints of parameters and F1. Nothing of it is shipped with 1Studio:
//! the file is read where the platform is installed, as the Configurator reads it.
//!
//! The .hbk is a 1C container; its `FileStorage` is a zip of HTML pages, one a type or a member.

use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Type,
    Method,
    Property,
    Event,
    Ctor,
}

/// One page of the help: a type or a member of a type (the global context is the type «Глобальный контекст»).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    /// The type it belongs to (for a type: itself), in Russian and in English.
    pub owner: String,
    pub owner_en: String,
    pub name: String,
    pub name_en: String,
    /// The page in the zip.
    pub path: String,
}

/// A page read in full.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    /// Variants of syntax: `СтрШаблон(<Шаблон>, <Значение1-Значение10>)`.
    pub syntax: Vec<String>,
    pub params: Vec<Param>,
    pub returns: String,
    pub text: String,
    pub since: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Param {
    pub name: String,
    pub required: bool,
    pub text: String,
}

pub const GLOBAL: &str = "Глобальный контекст";

pub struct Help {
    /// The zip of the pages, its directory read once.
    zip: std::sync::Mutex<zip::ZipArchive<Cursor<Vec<u8>>>>,
    /// Pages read so far.
    pages: std::sync::Mutex<HashMap<String, Page>>,
    pub items: Vec<Item>,
    /// Lower-case Russian and English names → items.
    by_name: HashMap<String, Vec<usize>>,
    /// Lower-case type names (Russian and English) → the members of the type.
    by_owner: HashMap<String, Vec<usize>>,
    pub source: PathBuf,
}

/// The newest syntax helper among the installed platforms.
pub fn find_hbk() -> Option<PathBuf> {
    let roots: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(std::env::var_os).map(|p| PathBuf::from(p).join("1cv8")).collect()
    } else {
        vec![PathBuf::from("/opt/1cv8/x86_64"), PathBuf::from("/opt/1cv8/i386"), PathBuf::from("/opt/1C/v8.3/x86_64")]
    };
    let mut found: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let ver: Vec<u32> = e.file_name().to_string_lossy().split('.').map(|x| x.parse().unwrap_or(0)).collect();
            for f in [e.path().join("shcntx_ru.hbk"), e.path().join("bin").join("shcntx_ru.hbk")] {
                if f.is_file() {
                    found.push((ver.clone(), f));
                }
            }
        }
        if root.join("shcntx_ru.hbk").is_file() {
            found.push((vec![0], root.join("shcntx_ru.hbk")));
        }
    }
    found.sort();
    found.pop().map(|x| x.1)
}

// ---- the 1C container (8.x): blocks with a text header, a table of contents, entries of header + data ----

fn block_header(d: &[u8], pos: usize) -> Option<(usize, usize, usize)> {
    let h = d.get(pos..pos + 31)?;
    let hex = |a: usize| usize::from_str_radix(std::str::from_utf8(&h[a..a + 8]).ok()?, 16).ok();
    Some((hex(2)?, hex(11)?, hex(20)?))
}

fn read_doc(d: &[u8], mut pos: usize) -> Option<Vec<u8>> {
    let (total, _, _) = block_header(d, pos)?;
    let mut out = Vec::with_capacity(total);
    loop {
        let (_, size, next) = block_header(d, pos)?;
        out.extend_from_slice(d.get(pos + 31..pos + 31 + size)?);
        if next == 0x7fff_ffff || out.len() >= total {
            break;
        }
        pos = next;
    }
    out.truncate(total);
    Some(out)
}

/// The entry `name` of a 1C container.
pub fn container_entry(d: &[u8], name: &str) -> Option<Vec<u8>> {
    if d.get(..4)? != [0xff, 0xff, 0xff, 0x7f] {
        return None;
    }
    let toc = read_doc(d, 16)?;
    for c in toc.as_chunks::<12>().0 {
        let head = u32::from_le_bytes(c[0..4].try_into().ok()?) as usize;
        let data = u32::from_le_bytes(c[4..8].try_into().ok()?) as usize;
        if head == 0x7fff_ffff {
            break;
        }
        let h = read_doc(d, head)?;
        let n: Vec<u16> = h.get(20..)?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        let entry = String::from_utf16_lossy(&n);
        if entry.trim_end_matches('\0') == name {
            return read_doc(d, data);
        }
    }
    None
}

// ---- HTML of the pages ----

/// Text without tags, with entities decoded and blanks folded.
pub fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag = String::new();
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.to_ascii_lowercase();
                if t.starts_with("br") || t.starts_with("p ") || t == "p" || t.starts_with("/p") || t.starts_with("div") || t.starts_with("/div") || t.starts_with("li") {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    let out = out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&nbsp;", " ").replace("&#160;", " ").replace("&amp;", "&");
    // blanks folded inside lines, empty lines folded to one
    let mut lines: Vec<String> = Vec::new();
    for l in out.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() && lines.last().is_none_or(|x| x.is_empty()) {
            continue;
        }
        lines.push(l);
    }
    while lines.last().is_some_and(|x| x.is_empty()) {
        lines.pop();
    }
    lines.join("\n").trim_start_matches('\u{feff}').trim().to_string()
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

/// «А.Б (X.Y)» → (А, Б, X, Y); «А (X)» → (А, "", X, "").
fn split_title(t: &str) -> (String, String, String, String) {
    let (ru, en) = match t.rfind(" (") {
        Some(i) if t.ends_with(')') => (&t[..i], &t[i + 2..t.len() - 1]),
        _ => (t, ""),
    };
    let two = |s: &str| match s.rsplit_once('.') {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (s.trim().to_string(), String::new()),
    };
    let (a, b) = two(ru);
    let (x, y) = two(en);
    (a, b, x, y)
}

/// The page split by its chapters («Синтаксис:», «Параметры:», …).
pub fn parse_page(html: &str) -> Page {
    let title = between(html, "V8SH_pagetitle\">", "</h1>").map(plain).unwrap_or_default();
    let mut p = Page { title, ..Default::default() };
    p.since = between(html, "class=\"not_used\">", "</p>").map(plain).unwrap_or_default();
    let mut parts = html.split("<p class=\"V8SH_chapter\">");
    let head = parts.next().unwrap_or("");
    // a page without chapters (a property): the text after the heading
    let mut intro = head.rsplit("</p>").next().map(plain).unwrap_or_default();
    if intro.starts_with("Доступен") {
        intro.clear();
    }
    for part in parts {
        let (name, body) = part.split_once("</p>").unwrap_or((part, ""));
        let name = plain(name);
        let name = name.trim_end_matches(':');
        match name {
            "Синтаксис" => {
                for v in body.split("<p class=\"V8SH_title\">") {
                    let t = plain(v);
                    for l in t.lines() {
                        if l.contains('(') && !l.starts_with("Вариант синтаксиса") && !l.starts_with("Параметры") {
                            p.syntax.push(l.to_string());
                        }
                    }
                }
            }
            "Параметры" => {
                for r in body.split("<div class=\"V8SH_rubric\">").skip(1) {
                    let t = plain(r);
                    let (first, rest) = t.split_once('\n').unwrap_or((&t, ""));
                    let required = first.contains("(обязательный)");
                    let name = first.split('>').next().unwrap_or("").trim_start_matches('<').trim().to_string();
                    if p.params.iter().all(|x| x.name != name) {
                        p.params.push(Param { name, required, text: rest.trim().to_string() });
                    }
                }
            }
            "Возвращаемое значение" => p.returns = plain(body),
            "Описание" => p.text = plain(body),
            _ => {}
        }
    }
    if p.text.is_empty() {
        p.text = intro;
    }
    p
}

fn kind_of(path: &str) -> Option<ItemKind> {
    let file = path.rsplit('/').next()?;
    if file.starts_with("__") {
        return None;
    }
    let segs: Vec<&str> = path.split('/').collect();
    let dir = segs.iter().rev().skip(1).find(|s| !s.starts_with("catalog"))?;
    Some(match *dir {
        "methods" => ItemKind::Method,
        "properties" => ItemKind::Property,
        "events" => ItemKind::Event,
        "ctors" => ItemKind::Ctor,
        "fields" | "params" | "formparams" => return None,
        _ => {
            if file.starts_with("catalog") {
                return None;
            }
            ItemKind::Type
        }
    })
}

impl Help {
    pub fn load(path: &Path) -> Result<Help> {
        let d = std::fs::read(path).with_context(|| path.display().to_string())?;
        let Some(zip) = container_entry(&d, "FileStorage") else { bail!("{}: нет FileStorage — это не справка 1С", path.display()) };
        Help::from_zip(zip, path)
    }

    pub fn from_zip(zip: Vec<u8>, source: &Path) -> Result<Help> {
        let mut z = zip::ZipArchive::new(Cursor::new(zip))?;
        let mut items = Vec::new();
        let mut buf = Vec::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let path = f.name()?.to_string();
            if !path.ends_with(".html") {
                continue;
            }
            let Some(kind) = kind_of(&path) else { continue };
            // the title is at the start of the page
            buf.clear();
            let mut head = [0u8; 1024];
            let n = f.read(&mut head)?;
            buf.extend_from_slice(&head[..n]);
            if !buf.windows(5).any(|w| w == b"</h1>") {
                f.read_to_end(&mut buf)?;
            }
            let html = String::from_utf8_lossy(&buf);
            let Some(t) = between(&html, "V8SH_pagetitle\">", "</h1>") else { continue };
            let title = plain(t);
            let item = if kind == ItemKind::Type {
                let (ru, en) = match title.rfind(" (") {
                    Some(i) if title.ends_with(')') => (title[..i].to_string(), title[i + 2..title.len() - 1].to_string()),
                    _ => (title.clone(), String::new()),
                };
                Item { kind, owner: ru.clone(), owner_en: en.clone(), name: ru, name_en: en, path }
            } else {
                let (a, b, x, y) = split_title(&title);
                Item { kind, owner: a, owner_en: x, name: b, name_en: y, path }
            };
            items.push(item);
        }
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut by_owner: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, it) in items.iter().enumerate() {
            by_name.entry(it.name.to_lowercase()).or_default().push(i);
            if !it.name_en.is_empty() {
                by_name.entry(it.name_en.to_lowercase()).or_default().push(i);
            }
            if it.kind != ItemKind::Type {
                by_owner.entry(it.owner.to_lowercase()).or_default().push(i);
                if !it.owner_en.is_empty() && it.owner_en != it.owner {
                    by_owner.entry(it.owner_en.to_lowercase()).or_default().push(i);
                }
            }
        }
        Ok(Help { zip: std::sync::Mutex::new(z), pages: Default::default(), items, by_name, by_owner, source: source.to_path_buf() })
    }

    /// The members of a type (methods, properties, events), by its Russian or English name.
    pub fn members(&self, ty: &str) -> Vec<&Item> {
        self.by_owner.get(&ty.to_lowercase()).map(|v| v.iter().map(|&i| &self.items[i]).filter(|x| x.kind != ItemKind::Ctor).collect()).unwrap_or_default()
    }

    pub fn globals(&self) -> Vec<&Item> {
        self.members(GLOBAL)
    }

    /// Items named so (any case, Russian or English).
    pub fn named(&self, name: &str) -> Vec<&Item> {
        self.by_name.get(&name.to_lowercase()).map(|v| v.iter().map(|&i| &self.items[i]).collect()).unwrap_or_default()
    }

    /// A member of a type, or of the global context with `ty` = None.
    pub fn member(&self, ty: Option<&str>, name: &str) -> Option<&Item> {
        let n = name.to_lowercase();
        self.members(ty.unwrap_or(GLOBAL)).into_iter().find(|x| x.name.to_lowercase() == n || x.name_en.to_lowercase() == n)
    }

    /// A type by its name (Russian or English).
    pub fn type_named(&self, name: &str) -> Option<&Item> {
        self.named(name).into_iter().find(|x| x.kind == ItemKind::Type)
    }

    /// The constructors of a type (`Новый Тип(…)`).
    pub fn ctors(&self, ty: &str) -> Vec<&Item> {
        self.by_owner.get(&ty.to_lowercase()).map(|v| v.iter().map(|&i| &self.items[i]).filter(|x| x.kind == ItemKind::Ctor).collect()).unwrap_or_default()
    }

    pub fn page(&self, item: &Item) -> Option<Page> {
        if let Some(p) = self.pages.lock().ok()?.get(&item.path) {
            return Some(p.clone());
        }
        let mut s = String::new();
        {
            let mut z = self.zip.lock().ok()?;
            let mut f = z.by_name(&item.path).ok()?;
            f.read_to_string(&mut s).ok()?;
        }
        let p = parse_page(&s);
        self.pages.lock().ok()?.insert(item.path.clone(), p.clone());
        Some(p)
    }

    /// The version of the platform the help came from (its folder), if it is in the path.
    pub fn version(&self) -> String {
        self.source.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).filter(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit())).unwrap_or_default()
    }

    /// The types whose Russian name starts with `prefix` (managers of metadata: «СправочникМенеджер.»).
    pub fn types_starting(&self, prefix: &str) -> Vec<&Item> {
        self.items.iter().filter(|x| x.kind == ItemKind::Type && x.name.starts_with(prefix)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "\u{feff}<html><body><h1 class=\"V8SH_pagetitle\">Глобальный контекст.СтрШаблон (Global context.StrTemplate)</h1><p class=\"V8SH_title\">Глобальный контекст (Global context)</p><p class=\"V8SH_heading\">СтрШаблон (StrTemplate)</p><div class=\"__SINCE_SHOW_STYLE__\"><p class=\"not_used\">Доступен, начиная с версии 8.3.6.</p></div><p class=\"V8SH_chapter\">Синтаксис:</p>СтрШаблон(&lt;Шаблон&gt;, &lt;Значение1-Значение10&gt;)<p class=\"V8SH_chapter\">Параметры:</p><div class=\"V8SH_rubric\"> <p style=\"x\">&lt;Шаблон&gt; (обязательный)</div>Тип: <a href=\"v8help://x\">Строка</a>. <br>Строка с маркерами.<div class=\"V8SH_rubric\"> <p>&lt;Значение1-Значение10&gt; (необязательный)</div>Тип: Произвольный.<p class=\"V8SH_chapter\">Возвращаемое значение:</p>Тип: Строка.<p class=\"V8SH_chapter\">Описание:</p>Подставляет параметры в шаблон.</body></html>";

    #[test]
    fn reads_a_page() {
        let p = parse_page(PAGE);
        assert_eq!(p.title, "Глобальный контекст.СтрШаблон (Global context.StrTemplate)");
        assert_eq!(p.syntax, ["СтрШаблон(<Шаблон>, <Значение1-Значение10>)"]);
        assert_eq!(p.params.len(), 2);
        assert_eq!(p.params[0].name, "Шаблон");
        assert!(p.params[0].required && !p.params[1].required);
        assert!(p.params[0].text.contains("Тип: Строка"), "{}", p.params[0].text);
        assert_eq!(p.returns, "Тип: Строка.");
        assert_eq!(p.text, "Подставляет параметры в шаблон.");
        assert!(p.since.contains("8.3.6"));
        assert_eq!(split_title("Структура (Structure)"), ("Структура".into(), "".into(), "Structure".into(), "".into()));
    }

    #[test]
    fn index_of_a_small_zip() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (p, t) in [
                ("objects/Global context/methods/catalog20/StrTemplate1.html", PAGE.to_string()),
                ("objects/catalog234/Structure.html", "<h1 class=\"V8SH_pagetitle\">Структура (Structure)</h1>".into()),
                ("objects/catalog234/Structure/methods/Insert2.html", "<h1 class=\"V8SH_pagetitle\">Структура.Вставить (Structure.Insert)</h1>".into()),
                ("objects/catalog234/Structure/ctors/ctor3.html", "<h1 class=\"V8SH_pagetitle\">Структура.По умолчанию</h1>".into()),
                ("objects/catalog234.html", "<h1 class=\"V8SH_pagetitle\">Универсальные коллекции</h1>".into()),
            ] {
                w.start_file(p, o).unwrap();
                std::io::Write::write_all(&mut w, t.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        let h = Help::from_zip(buf.into_inner(), Path::new("x")).unwrap();
        assert_eq!(h.items.len(), 4);
        assert_eq!(h.globals().len(), 1);
        assert_eq!(h.member(None, "strtemplate").unwrap().name, "СтрШаблон");
        assert_eq!(h.members("Structure")[0].name, "Вставить");
        assert_eq!(h.ctors("Структура").len(), 1);
        assert!(h.type_named("структура").is_some());
        let p = h.page(h.member(None, "СтрШаблон").unwrap()).unwrap();
        assert_eq!(p.params[0].name, "Шаблон");
    }

    /// The help of an installed platform, if there is one on this computer.
    #[test]
    fn installed_platform_help() {
        let Some(f) = find_hbk() else { return };
        let t = std::time::Instant::now();
        let h = Help::load(&f).unwrap();
        eprintln!("{}: {} pages in {:?}", f.display(), h.items.len(), t.elapsed());
        assert!(h.items.len() > 10_000);
        assert!(h.globals().len() > 300);
        let st = h.member(None, "СтрШаблон").unwrap();
        let p = h.page(st).unwrap();
        assert!(p.params.iter().any(|x| x.name == "Шаблон"), "{p:?}");
        assert!(h.members("Структура").iter().any(|x| x.name == "Вставить"));
        assert!(h.members("Запрос").iter().any(|x| x.name == "Выполнить"));
        assert!(!h.types_starting("СправочникМенеджер").is_empty(), "{:?}", h.items.iter().filter(|x| x.kind == ItemKind::Type && x.name.contains("Менеджер")).take(5).collect::<Vec<_>>());
    }
}
