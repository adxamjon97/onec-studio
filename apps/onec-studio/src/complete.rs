//! Completion, hints of parameters and F1 for «Редактор»: what is written before the cursor, what can come
//! there, and what a word is. Sources: the module itself (its procedures, functions, variables), the project
//! (common modules and their export methods, objects of metadata) and the syntax helper of the installed
//! platform ([`crate::synhelp`]).

use crate::synhelp::{Help, Item, ItemKind};
use crate::typing::{self, Form, Objects, Ty};
use crate::workspace::{Format, Kind, Module, Project};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A procedure or function of a module.
#[derive(Clone, Debug, PartialEq)]
pub struct Method {
    pub name: String,
    pub params: Vec<String>,
    pub export: bool,
    pub func: bool,
    /// Its first line (from 0).
    pub line: usize,
    /// The comment right above it.
    pub doc: String,
}

impl Method {
    pub fn signature(&self) -> String {
        format!("{}({}){}", self.name, self.params.join(", "), if self.export { " Экспорт" } else { "" })
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The procedures and functions of a module, with parameters over several lines too.
pub fn methods_of(text: &str) -> Vec<Method> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let t = lines[k].trim_start();
        let low = t.to_lowercase();
        let head = ["процедура ", "функция ", "procedure ", "function "].into_iter().find(|h| low.starts_with(h));
        let Some(head) = head else {
            k += 1;
            continue;
        };
        let func = head.starts_with('ф') || head.starts_with('f');
        let rest = &t[head.len()..];
        let name: String = rest.trim_start().chars().take_while(|c| is_ident(*c)).collect();
        // the parameters up to the closing bracket, maybe on the next lines
        let mut sig = rest.to_string();
        let mut j = k;
        while !sig.contains(')') && j + 1 < lines.len() && j < k + 30 {
            j += 1;
            sig.push(' ');
            sig.push_str(lines[j].trim());
        }
        let inside = sig.split_once('(').map(|x| x.1).unwrap_or("");
        let (args, after) = inside.split_once(')').unwrap_or((inside, ""));
        let params: Vec<String> = args.split(',').map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect();
        let al = after.to_lowercase();
        let export = al.contains("экспорт") || al.contains("export");
        // the comment above
        let mut doc = Vec::new();
        let mut d = k;
        while d > 0 {
            let l = lines[d - 1].trim();
            if let Some(c) = l.strip_prefix("//") {
                doc.push(c.trim().to_string());
                d -= 1;
            } else if l.starts_with('&') {
                d -= 1;
            } else {
                break;
            }
        }
        doc.reverse();
        if !name.is_empty() {
            out.push(Method { name, params, export, func, line: k, doc: doc.join("\n") });
        }
        k = j + 1;
    }
    out
}

/// Variables seen before line `upto` (from 0): `Перем`, assignments, parameters of the method around;
/// with the type when it is `= Новый Тип`.
pub fn vars_of(text: &str, upto: usize) -> Vec<(String, Option<String>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    let add = |n: String, t: Option<String>, out: &mut Vec<(String, Option<String>)>| {
        let low = n.to_lowercase();
        match out.iter_mut().find(|x| x.0.to_lowercase() == low) {
            Some(x) => {
                if t.is_some() {
                    x.1 = t;
                }
            }
            None => out.push((n, t)),
        }
    };
    // the method the line is in: its parameters
    if let Some(m) = methods_of(text).into_iter().filter(|m| m.line <= upto).last() {
        for p in &m.params {
            let p = p.trim_start_matches("Знач ").trim_start_matches("Val ");
            let n: String = p.chars().take_while(|c| is_ident(*c)).collect();
            if !n.is_empty() {
                add(n, None, &mut out);
            }
        }
    }
    for l in lines.iter().take(upto + 1) {
        let t = l.trim();
        let low = t.to_lowercase();
        if let Some(rest) = low.strip_prefix("перем ").or_else(|| low.strip_prefix("var ")) {
            let start = t.len() - rest.len();
            for v in t[start..].split([',', ';']) {
                let n: String = v.trim().chars().take_while(|c| is_ident(*c)).collect();
                if !n.is_empty() {
                    add(n, None, &mut out);
                }
            }
            continue;
        }
        // `Имя = …`: a name at the start, then `=` (not `==`, there is none in 1C)
        let n: String = t.chars().take_while(|c| is_ident(*c)).collect();
        if n.is_empty() || n.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        let after = t[n.len()..].trim_start();
        if let Some(rhs) = after.strip_prefix('=') {
            let rhs = rhs.trim_start();
            let rl = rhs.to_lowercase();
            let ty = rl.strip_prefix("новый ").or_else(|| rl.strip_prefix("new ")).map(|x| {
                let s = rhs.len() - x.len();
                rhs[s..].chars().take_while(|c| is_ident(*c)).collect::<String>()
            });
            if !KEYWORDS.iter().any(|k| k.eq_ignore_ascii_case(&n) || k.to_lowercase() == n.to_lowercase()) {
                add(n, ty.filter(|t| !t.is_empty()), &mut out);
            }
        }
    }
    out
}

pub const KEYWORDS: &[&str] = &[
    "Если", "Тогда", "ИначеЕсли", "Иначе", "КонецЕсли", "Для", "Каждого", "Из", "По", "Цикл", "КонецЦикла", "Пока", "Процедура", "КонецПроцедуры", "Функция", "КонецФункции", "Возврат", "Продолжить", "Прервать", "Перем", "Экспорт", "Знач", "Новый", "Попытка", "Исключение", "КонецПопытки", "ВызватьИсключение", "И", "Или", "Не", "Истина", "Ложь", "Неопределено", "Null", "Выполнить", "ДобавитьОбработчик", "УдалитьОбработчик", "Асинх", "Ждать", "&НаКлиенте", "&НаСервере", "&НаСервереБезКонтекста", "&НаКлиентеНаСервереБезКонтекста", "#Область", "#КонецОбласти", "#Если", "#КонецЕсли",
];

/// Collections of metadata: the name in the code (ru, en), the folder of the dump, the help type of the manager.
pub const COLLECTIONS: &[(&str, &str, &str, &str)] = &[
    ("Справочники", "Catalogs", "Catalogs", "СправочникМенеджер"),
    ("Документы", "Documents", "Documents", "ДокументМенеджер"),
    ("Перечисления", "Enums", "Enums", "ПеречислениеМенеджер"),
    ("РегистрыСведений", "InformationRegisters", "InformationRegisters", "РегистрСведенийМенеджер"),
    ("РегистрыНакопления", "AccumulationRegisters", "AccumulationRegisters", "РегистрНакопленияМенеджер"),
    ("РегистрыБухгалтерии", "AccountingRegisters", "AccountingRegisters", "РегистрБухгалтерииМенеджер"),
    ("РегистрыРасчета", "CalculationRegisters", "CalculationRegisters", "РегистрРасчетаМенеджер"),
    ("Константы", "Constants", "Constants", "КонстантаМенеджер"),
    ("Обработки", "DataProcessors", "DataProcessors", "ОбработкаМенеджер"),
    ("Отчеты", "Reports", "Reports", "ОтчетМенеджер"),
    ("ПланыВидовХарактеристик", "ChartsOfCharacteristicTypes", "ChartsOfCharacteristicTypes", "ПланВидовХарактеристикМенеджер"),
    ("ПланыСчетов", "ChartsOfAccounts", "ChartsOfAccounts", "ПланСчетовМенеджер"),
    ("ПланыВидовРасчета", "ChartsOfCalculationTypes", "ChartsOfCalculationTypes", "ПланВидовРасчетаМенеджер"),
    ("ПланыОбмена", "ExchangePlans", "ExchangePlans", "ПланОбменаМенеджер"),
    ("БизнесПроцессы", "BusinessProcesses", "BusinessProcesses", "БизнесПроцессМенеджер"),
    ("Задачи", "Tasks", "Tasks", "ЗадачаМенеджер"),
    ("ЖурналыДокументов", "DocumentJournals", "DocumentJournals", "ЖурналДокументовМенеджер"),
];

fn collection(name: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    let n = name.to_lowercase();
    COLLECTIONS.iter().find(|c| c.0.to_lowercase() == n || c.1.to_lowercase() == n)
}

/// What a project offers to the code: common modules with their export methods, objects of metadata.
#[derive(Clone, Debug, Default)]
pub struct ProjectIndex {
    pub common: BTreeMap<String, (PathBuf, Vec<Method>)>,
    /// Folder of a collection → names of its objects.
    pub meta: BTreeMap<String, Vec<String>>,
    /// The objects with their attributes and tabular sections (ED-2b); an external processor or report — itself.
    pub objects: Objects,
}

/// The module being edited: the object it belongs to (its folder and name) and which module it is
/// (`ObjectModule`, `Form:Форма`…), as [`Module`] has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub folder: String,
    pub name: String,
    pub part: String,
}

impl Owner {
    pub fn of(m: &Module) -> Owner {
        Owner { folder: m.class.clone(), name: m.object.clone(), part: m.part.clone() }
    }

    fn object_module(&self) -> bool {
        self.part == "ObjectModule"
    }

    fn form_module(&self) -> bool {
        self.part.starts_with("Form:")
    }
}

impl ProjectIndex {
    pub fn scan(p: &Project, mods: &[Module]) -> ProjectIndex {
        let mut ix = ProjectIndex::default();
        for m in mods.iter().filter(|m| m.class == "CommonModules") {
            let text = std::fs::read_to_string(&m.path).unwrap_or_default();
            let ms = methods_of(text.trim_start_matches('\u{feff}')).into_iter().filter(|m| m.export).collect();
            ix.common.insert(m.object.clone(), (m.path.clone(), ms));
        }
        let base = if p.format == Format::Edt { p.root.join("src") } else { p.root.clone() };
        for c in COLLECTIONS {
            let Ok(rd) = std::fs::read_dir(base.join(c.2)) else { continue };
            let mut names: Vec<String> = rd
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if p.format == Format::Edt {
                        e.path().is_dir().then_some(n)
                    } else {
                        n.strip_suffix(".xml").map(str::to_string)
                    }
                })
                .collect();
            names.sort();
            names.dedup();
            if !names.is_empty() {
                ix.meta.insert(c.2.to_string(), names);
            }
        }
        let edt = p.format == Format::Edt;
        ix.objects = Objects::scan(&p.root, edt);
        if matches!(p.kind, Kind::Processor | Kind::Report) {
            let folder = if p.kind == Kind::Processor { "ExternalDataProcessors" } else { "ExternalReports" };
            let meta = if edt {
                std::fs::read_to_string(p.root.join("src").join(folder).join(&p.name).join(format!("{}.mdo", p.name))).ok().map(|t| typing::mdo_meta(&t))
            } else {
                std::fs::read_to_string(p.root.join(format!("{}.xml", p.name))).ok().map(|t| crate::querybuild::object_meta(&t))
            };
            if let Some(m) = meta {
                ix.objects.insert(folder, &p.name, m);
            }
        }
        // objects with modules only (the folder has no XML of its own): from the modules
        for m in mods {
            if let Some(c) = COLLECTIONS.iter().find(|c| c.2 == m.class) {
                let v = ix.meta.entry(c.2.to_string()).or_default();
                if !v.contains(&m.object) {
                    v.push(m.object.clone());
                    v.sort();
                }
            }
        }
        ix
    }

    fn common_module(&self, name: &str) -> Option<(&String, &(PathBuf, Vec<Method>))> {
        let n = name.to_lowercase();
        self.common.iter().find(|(k, _)| k.to_lowercase() == n)
    }
}

/// What is before the cursor: `Справочники.Товары.Най` → chain [Справочники, Товары], prefix «Най».
#[derive(Clone, Debug, PartialEq)]
pub struct Ctx {
    pub chain: Vec<String>,
    pub prefix: String,
    /// Where the prefix starts in the line (byte).
    pub start: usize,
    /// `Новый ` right before the prefix.
    pub new: bool,
}

/// The state of a line before `at`: inside a string or a comment there is nothing to complete.
fn code_part(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if t.starts_with('|') {
        // a line of a text over several lines (a query): a string unless it is closed on it
        let q = t.matches('"').count();
        if q % 2 == 0 {
            return None;
        }
    }
    let mut in_str = t.starts_with('|');
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => in_str = !in_str,
            b'/' if !in_str && b.get(i + 1) == Some(&b'/') => return None,
            _ => {}
        }
        i += 1;
    }
    (!in_str).then_some(line)
}

/// The identifiers chained by dots that end at `end` (byte) of `s`, calls `()` kept as `Имя()`.
fn chain_before(s: &str, end: usize) -> Vec<String> {
    let chars: Vec<(usize, char)> = s[..end].char_indices().collect();
    let mut k = chars.len();
    let mut out = Vec::new();
    loop {
        if k == 0 || chars[k - 1].1 != '.' {
            break;
        }
        k -= 1;
        // `…()` before the dot: skip the brackets
        let mut call = false;
        if k > 0 && chars[k - 1].1 == ')' {
            let mut depth = 0;
            while k > 0 {
                k -= 1;
                match chars[k].1 {
                    ')' => depth += 1,
                    '(' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            call = true;
        }
        let stop = k;
        while k > 0 && is_ident(chars[k - 1].1) {
            k -= 1;
        }
        if k == stop {
            break;
        }
        let name: String = chars[k..stop].iter().map(|x| x.1).collect();
        out.push(if call { format!("{name}()") } else { name });
    }
    out.reverse();
    out
}

/// The context of completion at the end of `before` (the line up to the cursor).
pub fn context(before: &str) -> Option<Ctx> {
    let before = code_part(before)?;
    let chars: Vec<(usize, char)> = before.char_indices().collect();
    let mut k = chars.len();
    while k > 0 && is_ident(chars[k - 1].1) {
        k -= 1;
    }
    if k > 0 && matches!(chars[k - 1].1, '&' | '#') {
        k -= 1;
    }
    let start = chars.get(k).map_or(before.len(), |x| x.0);
    let prefix = before[start..].to_string();
    let chain = chain_before(before, start);
    let low = before[..start].trim_end().to_lowercase();
    let new = chain.is_empty() && (low.ends_with("новый") || low.ends_with("new")) && before[..start].ends_with(' ');
    Some(Ctx { chain, prefix, start, new })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CandKind {
    Variable,
    Method,
    Module,
    Meta,
    Property,
    Global,
    Type,
    Event,
    Keyword,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
    pub label: String,
    pub insert: String,
    pub kind: CandKind,
    pub detail: String,
}

fn help_cand(it: &Item, kind: CandKind) -> Cand {
    let call = matches!(it.kind, ItemKind::Method);
    Cand { label: it.name.clone(), insert: if call { format!("{}(", it.name) } else { it.name.clone() }, kind, detail: if it.name_en.is_empty() { String::new() } else { it.name_en.clone() } }
}

fn method_cand(m: &Method) -> Cand {
    Cand { label: m.name.clone(), insert: format!("{}(", m.name), kind: CandKind::Method, detail: m.signature() }
}

/// The type of the first link of a chain: a variable `= Новый Тип`.
fn var_type(text: &str, line: usize, name: &str) -> Option<String> {
    let n = name.to_lowercase();
    vars_of(text, line).into_iter().find(|v| v.0.to_lowercase() == n).and_then(|v| v.1)
}

/// What a variable was last given before line `line` (from 0): `Имя = <цепочка>;` or `Для Каждого Имя Из <цепочка> Цикл`,
/// the chain as [`chain_before`] gives it and whether it is the item of a loop.
fn var_source(text: &str, line: usize, name: &str) -> Option<(Vec<String>, bool)> {
    let n = name.to_lowercase();
    let lines: Vec<&str> = text.split('\n').take(line + 1).collect();
    for l in lines.iter().rev() {
        let t = code_part(l).unwrap_or("").trim();
        let low = t.to_lowercase();
        // a loop over a collection
        for (each, from) in [("для каждого ", " из "), ("for each ", " in ")] {
            if let Some(rest) = low.strip_prefix(each) {
                let v: String = rest.chars().take_while(|c| is_ident(*c)).collect();
                if v == n {
                    let at = rest.find(from)? + from.len();
                    let src = &t[t.len() - rest.len() + at..];
                    let src = src.split_whitespace().next().unwrap_or("");
                    let chain = chain_before(&format!("{src}."), src.len() + 1);
                    return (!chain.is_empty()).then_some((chain, true));
                }
            }
        }
        let v: String = t.chars().take_while(|c| is_ident(*c)).collect();
        if v.to_lowercase() != n {
            continue;
        }
        let Some(rhs) = t[v.len()..].trim_start().strip_prefix('=') else { continue };
        let rhs = rhs.trim().trim_end_matches(';').trim_end();
        if rhs.to_lowercase().starts_with("новый ") || rhs.to_lowercase().starts_with("new ") {
            return None; // the help type, from vars_of
        }
        // the whole right side must be one chain
        let chain = chain_before(&format!("{rhs}."), rhs.len() + 1);
        let joined: usize = chain.iter().map(|x| x.chars().count()).sum::<usize>() + chain.len().saturating_sub(1);
        let simple = rhs.chars().filter(|c| !c.is_whitespace()).count() == joined || rhs.ends_with(')');
        return (!chain.is_empty() && simple).then_some((chain, false));
    }
    None
}

/// The type of a value written as a chain (`Справочники.Товары.СоздатьЭлемент()`, `Стр.Номенклатура`).
pub fn type_of(chain: &[String], text: &str, line: usize, ix: Option<&ProjectIndex>, owner: Option<&Owner>) -> Option<Ty> {
    type_at(chain, text, line, ix, owner, 0)
}

fn type_at(chain: &[String], text: &str, line: usize, ix: Option<&ProjectIndex>, owner: Option<&Owner>, depth: u8) -> Option<Ty> {
    if depth > 6 {
        return None;
    }
    let empty = Objects::default();
    let objs = ix.map_or(&empty, |ix| &ix.objects);
    let first = chain.first()?;
    let f = first.to_lowercase();
    let (mut ty, rest) = if let Some(c) = collection(first) {
        let name = chain.get(1)?;
        let shown = objs.get(c.2, name).map_or_else(|| name.clone(), |(n, _)| n.clone());
        (Ty::Obj { folder: c.2.to_string(), name: shown, form: Form::Manager }, &chain[2..])
    } else if let (Some(o), true) = (owner, matches!(f.as_str(), "этотобъект" | "thisobject" | "объект" | "object")) {
        let form = if matches!(f.as_str(), "объект" | "object") && o.form_module() { Form::FormData } else if o.object_module() && matches!(f.as_str(), "этотобъект" | "thisobject") { Form::Object } else { return None };
        (Ty::Obj { folder: o.folder.clone(), name: o.name.clone(), form }, &chain[1..])
    } else if let Some((src, each)) = var_source(text, line, first) {
        let t = type_at(&src, text, line.saturating_sub(1), ix, owner, depth + 1)?;
        (if each { typing::item_of(&t)? } else { t }, &chain[1..])
    } else if let Some(t) = var_type(text, line, first) {
        (Ty::Help(t), &chain[1..])
    } else if let Some(o) = owner.filter(|o| o.object_module()) {
        // an attribute of the object, written bare in its module
        let me = Ty::Obj { folder: o.folder.clone(), name: o.name.clone(), form: Form::Object };
        (typing::member_ty(&me, first, objs)?, &chain[1..])
    } else {
        return None;
    };
    for m in rest {
        ty = typing::member_ty(&ty, m, objs)?;
    }
    Some(ty)
}

/// What a value of type `ty` offers after a dot.
fn members_of(ty: &Ty, ix: Option<&ProjectIndex>, help: Option<&Help>) -> Vec<Cand> {
    let empty = Objects::default();
    let objs = ix.map_or(&empty, |ix| &ix.objects);
    let mut out: Vec<Cand> = Vec::new();
    // the attributes of the project come before the platform's members (Meta sorts before Property)
    let prop = |name: &str, detail: &str| Cand { label: name.to_string(), insert: name.to_string(), kind: CandKind::Meta, detail: detail.to_string() };
    match ty {
        Ty::Obj { folder, name, form } if *form != Form::Manager => {
            if let Some((n, meta)) = objs.get(folder, name) {
                out.extend(typing::object_fields(folder, n, meta).iter().map(|f| prop(&f.name, &f.ty)));
                out.extend(meta.sections.iter().map(|(s, _)| prop(s, "табличная часть")));
            }
        }
        Ty::Row { folder, name, section } => {
            out.push(prop("НомерСтроки", "Число"));
            if let Some((_, meta)) = objs.get(folder, name) {
                if let Some((_, fields)) = meta.sections.iter().find(|(s, _)| s == section) {
                    out.extend(fields.iter().map(|f| prop(&f.name, &f.ty)));
                }
            }
        }
        _ => {}
    }
    if let Some(h) = help {
        if let Some(t) = typing::help_name(ty, h) {
            let own: std::collections::HashSet<String> = out.iter().map(|c| c.label.to_lowercase()).collect();
            out.extend(
                h.members(&t)
                    .into_iter()
                    // `<Имя реквизита>` and the like: the help's placeholders for what the project has
                    .filter(|it| !it.name.starts_with('<') && !own.contains(&it.name.to_lowercase()))
                    .map(|it| help_cand(it, match it.kind { ItemKind::Method => CandKind::Global, ItemKind::Event => CandKind::Event, _ => CandKind::Property })),
            );
        }
    }
    out
}

/// What comes after the dot of a chain: a common module's methods, the objects of a collection, the members of a typed value.
fn chain_members(ctx_chain: &[String], text: &str, line: usize, ix: Option<&ProjectIndex>, help: Option<&Help>, owner: Option<&Owner>) -> Option<Vec<Cand>> {
    let first = ctx_chain.first()?;
    // a common module
    if ctx_chain.len() == 1 {
        if let Some((_, (_, ms))) = ix.and_then(|ix| ix.common_module(first)) {
            return Some(ms.iter().map(method_cand).collect());
        }
    }
    if let Some(c) = collection(first) {
        if ctx_chain.len() == 1 {
            return Some(ix.and_then(|ix| ix.meta.get(c.2)).map(|v| v.iter().map(|n| Cand { label: n.clone(), insert: n.clone(), kind: CandKind::Meta, detail: c.0.to_string() }).collect()).unwrap_or_default());
        }
        if ctx_chain.len() == 2 {
            let h = help?;
            let ty = h.types_starting(c.3).into_iter().next()?;
            return Some(h.members(&ty.name).into_iter().map(|it| help_cand(it, if it.kind == ItemKind::Method { CandKind::Global } else { CandKind::Property })).collect());
        }
    }
    let ty = type_of(ctx_chain, text, line, ix, owner)?;
    Some(members_of(&ty, ix, help))
}

/// Candidates for the context, best first.
pub fn candidates(ctx: &Ctx, text: &str, line: usize, ix: Option<&ProjectIndex>, help: Option<&Help>, owner: Option<&Owner>) -> Vec<Cand> {
    let mut all: Vec<Cand> = Vec::new();
    if !ctx.chain.is_empty() {
        all = chain_members(&ctx.chain, text, line, ix, help, owner).unwrap_or_default();
    } else if ctx.new {
        if let Some(h) = help {
            let mut seen = std::collections::HashSet::new();
            for it in h.items.iter().filter(|x| x.kind == ItemKind::Ctor) {
                if seen.insert(it.owner.clone()) {
                    all.push(Cand { label: it.owner.clone(), insert: it.owner.clone(), kind: CandKind::Type, detail: it.owner_en.clone() });
                }
            }
        }
    } else {
        if ctx.prefix.is_empty() {
            return vec![];
        }
        for (n, t) in vars_of(text, line) {
            all.push(Cand { label: n.clone(), insert: n, kind: CandKind::Variable, detail: t.unwrap_or_default() });
        }
        all.extend(methods_of(text).iter().map(method_cand));
        // the object module: its attributes and tabular sections are written bare
        if let (Some(o), Some(ix)) = (owner.filter(|o| o.object_module()), ix) {
            let me = Ty::Obj { folder: o.folder.clone(), name: o.name.clone(), form: Form::Object };
            all.extend(members_of(&me, Some(ix), None).into_iter().map(|mut c| {
                c.kind = CandKind::Variable;
                c
            }));
        }
        if let Some(ix) = ix {
            all.extend(ix.common.keys().map(|n| Cand { label: n.clone(), insert: n.clone(), kind: CandKind::Module, detail: "общий модуль".into() }));
        }
        if let Some(h) = help {
            all.extend(h.globals().into_iter().map(|it| help_cand(it, CandKind::Global)));
        } else {
            all.extend(COLLECTIONS.iter().map(|c| Cand { label: c.0.into(), insert: c.0.into(), kind: CandKind::Meta, detail: c.1.into() }));
        }
        all.extend(KEYWORDS.iter().map(|k| Cand { label: k.to_string(), insert: k.to_string(), kind: CandKind::Keyword, detail: String::new() }));
    }
    rank(all, &ctx.prefix)
}

/// The cursor in a query right after `ВЫРАЗИТЬ(<поле> КАК Документ.X).` (or `CAST(... AS Document.X).`):
/// the object's folder and name, the prefix typed after the dot and where it starts (byte in `text`).
#[derive(Clone, Debug, PartialEq)]
pub struct QueryCast {
    pub folder: String,
    pub name: String,
    pub prefix: String,
    pub start: usize,
}

const QUERY_KINDS: &[(&str, &str, &str)] = &[
    ("Справочник", "Catalog", "Catalogs"),
    ("Документ", "Document", "Documents"),
    ("Перечисление", "Enum", "Enums"),
    ("ПланВидовХарактеристик", "ChartOfCharacteristicTypes", "ChartsOfCharacteristicTypes"),
    ("ПланСчетов", "ChartOfAccounts", "ChartsOfAccounts"),
    ("ПланВидовРасчета", "ChartOfCalculationTypes", "ChartsOfCalculationTypes"),
    ("ПланОбмена", "ExchangePlan", "ExchangePlans"),
    ("БизнесПроцесс", "BusinessProcess", "BusinessProcesses"),
    ("Задача", "Task", "Tasks"),
];

pub fn query_cast(text: &str, cursor: usize) -> Option<QueryCast> {
    let mut from = cursor.saturating_sub(2000);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    // the lines of a query literal: `|` and quotes are blanks here
    let w: Vec<(usize, char)> = text[from..cursor].char_indices().map(|(i, c)| (from + i, if c == '|' || c == '"' { ' ' } else { c })).collect();
    let mut k = w.len();
    while k > 0 && is_ident(w[k - 1].1) {
        k -= 1;
    }
    let start = w.get(k).map_or(cursor, |x| x.0);
    let prefix = text[start..cursor].to_string();
    let skip_ws = |mut k: usize| {
        while k > 0 && w[k - 1].1.is_whitespace() {
            k -= 1;
        }
        k
    };
    let mut k = skip_ws(k);
    if k == 0 || w[k - 1].1 != '.' {
        return None;
    }
    k = skip_ws(k - 1);
    if k == 0 || w[k - 1].1 != ')' {
        return None;
    }
    // back to the matching `(`
    let close = k - 1;
    let mut depth = 0;
    let mut open = None;
    for j in (0..=close).rev() {
        match w[j].1 {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    open = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let open = open?;
    let word: String = {
        let e = skip_ws(open);
        let mut b = e;
        while b > 0 && is_ident(w[b - 1].1) {
            b -= 1;
        }
        w[b..e].iter().map(|x| x.1).collect()
    };
    if !["выразить", "cast"].contains(&word.to_lowercase().as_str()) {
        return None;
    }
    let inner: String = w[open + 1..close].iter().map(|x| x.1).collect();
    // the type after the last ` КАК ` / ` AS `
    let words: Vec<&str> = inner.split_whitespace().collect();
    let at = words.iter().rposition(|x| x.eq_ignore_ascii_case("as") || x.to_lowercase() == "как")?;
    let ty = words.get(at + 1..)?.concat();
    let (kind, name) = ty.split_once('.')?;
    let kl = kind.to_lowercase();
    let folder = QUERY_KINDS.iter().find(|q| q.0.to_lowercase() == kl || q.1.to_lowercase() == kl)?.2;
    (!name.is_empty() && name.chars().all(is_ident)).then(|| QueryCast { folder: folder.to_string(), name: name.to_string(), prefix, start })
}

/// The fields of the object a `ВЫРАЗИТЬ(... КАК ...)` names, for completion after it.
pub fn query_cast_candidates(q: &QueryCast, ix: Option<&ProjectIndex>) -> Vec<Cand> {
    let meta = ix.and_then(|ix| ix.objects.get(&q.folder, &q.name)).map(|(_, m)| m.clone()).unwrap_or_default();
    let name = ix.and_then(|ix| ix.objects.get(&q.folder, &q.name)).map(|(n, _)| n.clone()).unwrap_or_else(|| q.name.clone());
    let tables = crate::querybuild::tables_of(&q.folder, &name, &meta);
    let all = tables
        .first()
        .map(|t| t.fields.iter().map(|f| Cand { label: f.name.clone(), insert: f.name.clone(), kind: CandKind::Property, detail: f.ty.clone() }).collect())
        .unwrap_or_default();
    rank(all, &q.prefix)
}

/// Only those that fit the prefix: starting with it first, then containing it; no twins; at most 80.
pub fn rank(all: Vec<Cand>, prefix: &str) -> Vec<Cand> {
    let p = prefix.to_lowercase();
    let mut scored: Vec<(u8, Cand)> = all
        .into_iter()
        .filter_map(|mut c| {
            let l = c.label.to_lowercase();
            if l == p && c.kind == CandKind::Keyword {
                return None;
            }
            let s = if l.starts_with(&p) {
                0
            } else if p.chars().count() >= 2 && l.contains(&p) {
                1
            } else if !p.is_empty() && p.is_ascii() && help_kind(c.kind) && !c.detail.is_empty() && c.detail.to_lowercase().starts_with(&p) {
                // written in English: the English name of the platform is offered and inserted
                let en = std::mem::replace(&mut c.detail, c.label.clone());
                c.insert = if c.insert.ends_with('(') { format!("{en}(") } else { en.clone() };
                c.label = en;
                0
            } else {
                return None;
            };
            Some((s, c))
        })
        .collect();
    scored.sort_by(|a, b| (a.0, a.1.kind, a.1.label.to_lowercase()).cmp(&(b.0, b.1.kind, b.1.label.to_lowercase())));
    let mut seen = std::collections::HashSet::new();
    scored.into_iter().map(|x| x.1).filter(|c| seen.insert(c.label.to_lowercase())).take(80).collect()
}

fn help_kind(k: CandKind) -> bool {
    matches!(k, CandKind::Global | CandKind::Property | CandKind::Type | CandKind::Event)
}

/// The call the cursor is in: the chain of its name and the number of the argument (from 0).
/// `before` is the text up to the cursor (a few lines are enough).
pub fn call_at(before: &str) -> Option<(Vec<String>, usize)> {
    let b: Vec<(usize, char)> = before.char_indices().collect();
    let mut stack: Vec<(usize, usize)> = Vec::new(); // (byte of «(», commas)
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        let c = b[i].1;
        match c {
            '"' => in_str = !in_str,
            '\n' => {
                // a string goes on with `|` on the next line
                let rest: String = b[i + 1..].iter().map(|x| x.1).take_while(|c| *c != '\n').collect();
                if in_str && !rest.trim_start().starts_with('|') {
                    in_str = false;
                }
            }
            '/' if !in_str && b.get(i + 1).map(|x| x.1) == Some('/') => {
                while i < b.len() && b[i].1 != '\n' {
                    i += 1;
                }
                continue;
            }
            '(' if !in_str => stack.push((b[i].0, 0)),
            ')' if !in_str => {
                stack.pop();
            }
            ',' if !in_str => {
                if let Some(t) = stack.last_mut() {
                    t.1 += 1;
                }
            }
            ';' if !in_str => stack.clear(),
            _ => {}
        }
        i += 1;
    }
    let (p, commas) = *stack.last()?;
    let head = &before[..p];
    let name: String = {
        let rev: String = head.chars().rev().take_while(|c| is_ident(*c)).collect();
        rev.chars().rev().collect()
    };
    if name.is_empty() {
        return None;
    }
    let start = p - name.len();
    let mut chain = chain_before(before, start);
    if chain.is_empty() {
        let low = head[..start].trim_end().to_lowercase();
        if (low.ends_with("новый") || low.ends_with("new")) && head[..start].ends_with(' ') {
            chain.push("Новый".into());
        }
    }
    chain.push(name);
    Some((chain, commas))
}

/// A hint of parameters: the signature and, for each parameter, its name and text.
#[derive(Clone, Debug, PartialEq)]
pub struct Sig {
    pub label: String,
    pub params: Vec<(String, String)>,
    pub text: String,
}

fn sig_of_method(m: &Method) -> Sig {
    Sig { label: m.signature(), params: m.params.iter().map(|p| (p.clone(), String::new())).collect(), text: m.doc.clone() }
}

fn sig_of_help(h: &Help, it: &Item) -> Option<Sig> {
    let p = h.page(it)?;
    let label = p.syntax.first().cloned().unwrap_or_else(|| format!("{}()", it.name));
    Some(Sig { label, params: p.params.iter().map(|x| (format!("{}{}", x.name, if x.required { "" } else { "?" }), x.text.clone())).collect(), text: p.text.lines().next().unwrap_or("").to_string() })
}

/// The hint for a call (its chain from [`call_at`]).
pub fn signature(chain: &[String], text: &str, line: usize, ix: Option<&ProjectIndex>, help: Option<&Help>, owner: Option<&Owner>) -> Option<Sig> {
    let name = chain.last()?;
    let n = name.to_lowercase();
    match chain {
        [_] => {
            if let Some(m) = methods_of(text).into_iter().find(|m| m.name.to_lowercase() == n) {
                return Some(sig_of_method(&m));
            }
            let h = help?;
            sig_of_help(h, h.member(None, name)?)
        }
        [new, ty] if new == "Новый" => {
            let h = help?;
            let c = h.ctors(ty);
            let mut s = sig_of_help(h, c.iter().find(|x| x.name != "По умолчанию").or(c.first())?)?;
            if !s.label.contains('(') {
                s.label = format!("Новый {ty}()");
            }
            Some(s)
        }
        [first, _] => {
            if let Some((_, (_, ms))) = ix.and_then(|ix| ix.common_module(first)) {
                return ms.iter().find(|m| m.name.to_lowercase() == n).map(sig_of_method);
            }
            let h = help?;
            if let Some(ty) = var_type(text, line, first) {
                return sig_of_help(h, h.member(Some(&ty), name)?);
            }
            typed_member(&chain[..1], name, text, line, ix, h, owner).and_then(|it| sig_of_help(h, &it))
        }
        [c, _, _] if collection(c).is_some() => {
            let h = help?;
            let ty = h.types_starting(collection(c)?.3).into_iter().next()?;
            sig_of_help(h, h.member(Some(&ty.name), name)?)
        }
        [.., _] => {
            let h = help?;
            typed_member(&chain[..chain.len() - 1], name, text, line, ix, h, owner).and_then(|it| sig_of_help(h, &it))
        }
        _ => None,
    }
}

/// The help item of `name` of the value a chain has.
fn typed_member(chain: &[String], name: &str, text: &str, line: usize, ix: Option<&ProjectIndex>, h: &Help, owner: Option<&Owner>) -> Option<Item> {
    let ty = type_of(chain, text, line, ix, owner)?;
    let t = typing::help_name(&ty, h)?;
    h.member(Some(&t), name).cloned()
}

/// Where F1 leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A line (from 0) of this module.
    Here(usize),
    /// A line of another module.
    Module(PathBuf, usize),
    /// A page of the syntax helper.
    Help(Item),
}

/// The word under the cursor at byte `at` of `line`, with the chain before it.
pub fn word_at(line: &str, at: usize) -> Option<(Vec<String>, String)> {
    let at = at.min(line.len());
    let mut a = at;
    while a > 0 {
        let c = line[..a].chars().next_back()?;
        if !is_ident(c) {
            break;
        }
        a -= c.len_utf8();
    }
    let mut b = at;
    while b < line.len() {
        let c = line[b..].chars().next()?;
        if !is_ident(c) {
            break;
        }
        b += c.len_utf8();
    }
    if a == b {
        return None;
    }
    let mut chain = chain_before(line, a);
    if chain.is_empty() {
        let low = line[..a].trim_end().to_lowercase();
        if (low.ends_with("новый") || low.ends_with("new")) && line[..a].ends_with(' ') {
            chain.push("Новый".into());
        }
    }
    Some((chain, line[a..b].to_string()))
}

/// What the word is (F1): own code first, then the help.
pub fn resolve(chain: &[String], word: &str, text: &str, line: usize, ix: Option<&ProjectIndex>, help: Option<&Help>, owner: Option<&Owner>) -> Option<Target> {
    let w = word.to_lowercase();
    match chain {
        [] => {
            if let Some(m) = methods_of(text).into_iter().find(|m| m.name.to_lowercase() == w) {
                return Some(Target::Here(m.line));
            }
            if let Some((_, (p, _))) = ix.and_then(|ix| ix.common_module(word)) {
                return Some(Target::Module(p.clone(), 0));
            }
            let h = help?;
            if let Some(ty) = var_type(text, line, word).and_then(|t| h.type_named(&t)) {
                return Some(Target::Help(ty.clone()));
            }
            h.member(None, word).or_else(|| h.type_named(word)).cloned().map(Target::Help)
        }
        [new] if new == "Новый" => help?.type_named(word).cloned().map(Target::Help),
        [first] => {
            if let Some((_, (p, ms))) = ix.and_then(|ix| ix.common_module(first)) {
                return ms.iter().find(|m| m.name.to_lowercase() == w).map(|m| Target::Module(p.clone(), m.line));
            }
            let h = help?;
            if let Some(c) = collection(first) {
                return h.types_starting(c.3).into_iter().next().cloned().map(Target::Help);
            }
            if let Some(ty) = var_type(text, line, first) {
                return h.member(Some(&ty), word).cloned().map(Target::Help);
            }
            typed_member(chain, word, text, line, ix, h, owner).map(Target::Help)
        }
        [c, _] if collection(c).is_some() => {
            let h = help?;
            let ty = h.types_starting(collection(c)?.3).into_iter().next()?;
            h.member(Some(&ty.name), word).cloned().map(Target::Help)
        }
        _ => typed_member(chain, word, text, line, ix, help?, owner).map(Target::Help),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: &str = "Перем Кэш;\n\n// Считает сумму.\n&НаСервере\nФункция Сумма(Знач А, Б = 0) Экспорт\n\tИтог = А + Б;\n\tСписок = Новый Массив;\n\tВозврат Итог;\nКонецФункции\n\nПроцедура Длинная(Первый,\n\t\tВторой)\n\tСумма(1, \nКонецПроцедуры";

    #[test]
    fn methods_and_variables() {
        let ms = methods_of(M);
        assert_eq!(ms.len(), 2);
        assert_eq!(ms[0].signature(), "Сумма(Знач А, Б = 0) Экспорт");
        assert!(ms[0].func && ms[0].export);
        assert_eq!(ms[0].doc, "Считает сумму.");
        assert_eq!(ms[0].line, 4);
        assert_eq!(ms[1].params, ["Первый", "Второй"]);
        let vs = vars_of(M, 7);
        let names: Vec<&str> = vs.iter().map(|v| v.0.as_str()).collect();
        assert_eq!(names, ["А", "Б", "Кэш", "Итог", "Список"]);
        assert_eq!(vs[4].1.as_deref(), Some("Массив"));
    }

    #[test]
    fn contexts() {
        let c = context("\tСправочники.Товары.Най").unwrap();
        assert_eq!(c.chain, ["Справочники", "Товары"]);
        assert_eq!(c.prefix, "Най");
        let c = context("Запрос.Выполнить().").unwrap();
        assert_eq!((c.chain.clone(), c.prefix.as_str()), (vec!["Запрос".to_string(), "Выполнить()".to_string()], ""));
        assert_eq!(context("\tА = \"Спр").map(|c| c.prefix), None);
        assert_eq!(context("\t// Спр"), None);
        assert_eq!(context("\t|ВЫБРАТЬ Спр"), None);
        let c = context("\tХ = Новый Стр").unwrap();
        assert!(c.new && c.prefix == "Стр");
        let c = context("&НаКл").unwrap();
        assert_eq!(c.prefix, "&НаКл");
        assert_eq!(c.start, 0);
    }

    #[test]
    fn candidates_from_the_module_and_project() {
        let mut ix = ProjectIndex::default();
        ix.common.insert("ОбщегоНазначения".into(), (PathBuf::from("/x/Module.bsl"), methods_of("Функция Значение(Ключ) Экспорт\nКонецФункции")));
        ix.meta.insert("Catalogs".into(), vec!["Валюты".into(), "Товары".into()]);
        let line = 7;
        let c = candidates(&context("\tСу").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c[0].label, "Сумма");
        assert_eq!(c[0].insert, "Сумма(");
        let c = candidates(&context("\tСп").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c[0].label, "Список");
        assert!(c.iter().any(|x| x.label == "Справочники"));
        let c = candidates(&context("\tОбщего").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c[0].kind, CandKind::Module);
        let c = candidates(&context("\tОбщегоНазначения.").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c[0].label, "Значение");
        let c = candidates(&context("\tСправочники.Т").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c.iter().map(|x| x.label.as_str()).collect::<Vec<_>>(), ["Товары"]);
        let c = candidates(&context("\tКонецФ").unwrap(), M, line, Some(&ix), None, None);
        assert_eq!(c[0].label, "КонецФункции");
        // twins and a keyword written in full are not offered
        assert!(candidates(&context("\tКонецФункции").unwrap(), M, line, Some(&ix), None, None).is_empty());
    }

    #[test]
    fn calls_and_words() {
        assert_eq!(call_at("\tСумма(1, "), Some((vec!["Сумма".to_string()], 1)));
        assert_eq!(call_at("\tХ = СтрШаблон(\"%1, %2\", Ф(1, 2), "), Some((vec!["СтрШаблон".to_string()], 2)));
        assert_eq!(call_at("\tОбщегоНазначения.Значение("), Some((vec!["ОбщегоНазначения".to_string(), "Значение".to_string()], 0)));
        assert_eq!(call_at("\tХ = Новый Структура(\"А\", "), Some((vec!["Новый".to_string(), "Структура".to_string()], 1)));
        assert_eq!(call_at("\tФ(1);\n\tХ = 2"), None);
        assert_eq!(call_at("\tФ(\"(\", "), Some((vec!["Ф".to_string()], 1)));
        let s = signature(&["Сумма".into()], M, 12, None, None, None).unwrap();
        assert_eq!(s.label, "Сумма(Знач А, Б = 0) Экспорт");
        assert_eq!(s.params.len(), 2);
        let line = "\tОбщегоНазначения.Значение(1)";
        assert_eq!(word_at(line, line.find("Знач").unwrap() + 2), Some((vec!["ОбщегоНазначения".to_string()], "Значение".to_string())));
        let mut ix = ProjectIndex::default();
        ix.common.insert("ОбщегоНазначения".into(), (PathBuf::from("/x/Module.bsl"), methods_of("\n\nФункция Значение(Ключ) Экспорт\nКонецФункции")));
        assert_eq!(resolve(&["ОбщегоНазначения".into()], "Значение", M, 0, Some(&ix), None, None), Some(Target::Module(PathBuf::from("/x/Module.bsl"), 2)));
        assert_eq!(resolve(&[], "Длинная", M, 0, Some(&ix), None, None), Some(Target::Here(10)));
    }

    fn typed_ix() -> ProjectIndex {
        let mut ix = ProjectIndex::default();
        ix.meta.insert("Documents".into(), vec!["Заказ".into()]);
        let f = |n: &str, t: &str| crate::querybuild::Field { name: n.into(), ty: t.into() };
        ix.objects.insert(
            "Documents",
            "Заказ",
            crate::querybuild::ObjectMeta { attributes: vec![f("Контрагент", "Справочник Контрагенты"), f("Комментарий", "Строка")], sections: vec![("Товары".into(), vec![f("Номенклатура", "Справочник Номенклатура"), f("Цена", "Число")])], ..Default::default() },
        );
        ix.objects.insert("Catalogs", "Контрагенты", crate::querybuild::ObjectMeta { attributes: vec![f("ИНН", "Строка")], ..Default::default() });
        ix
    }

    const T: &str = "Процедура П()\n\tДок = Документы.Заказ.СоздатьДокумент();\n\tСтр = Док.Товары.Добавить();\n\tДля Каждого Строка Из Док.Товары Цикл\n\t\tХ = 1;\n\tКонецЦикла;\n\tК = Док.Контрагент;\nКонецПроцедуры";

    fn labels(c: &[Cand]) -> Vec<&str> {
        c.iter().map(|x| x.label.as_str()).collect()
    }

    /// ED-2b: attributes and tabular sections along a chain, through variables and loops.
    #[test]
    fn attributes_along_chains() {
        let ix = typed_ix();
        let at = |s: &str, line: usize, owner: Option<&Owner>| candidates(&context(s).unwrap(), T, line, Some(&ix), None, owner);
        let c = at("\tДок.", 2, None);
        assert!(["Ссылка", "Номер", "Дата", "Контрагент", "Комментарий", "Товары"].iter().all(|n| labels(&c).contains(n)), "{c:?}");
        assert_eq!(c.iter().find(|x| x.label == "Контрагент").map(|x| x.detail.as_str()), Some("Справочник Контрагенты"));
        assert_eq!(labels(&at("\tДок.Конт", 2, None)), ["Контрагент"]);
        assert_eq!(labels(&at("\tДок.Контрагент.", 2, None)), ["ИНН", "Код", "Наименование", "ПометкаУдаления", "Предопределенный", "Ссылка"]);
        assert_eq!(labels(&at("\tСтр.", 3, None)), ["Номенклатура", "НомерСтроки", "Цена"]);
        assert_eq!(labels(&at("\t\tСтрока.Ц", 4, None)), ["Цена"]);
        assert_eq!(labels(&at("\tК.И", 7, None)), ["ИНН"]);
        // the form of the document: `Объект.`; its object module: `ЭтотОбъект.` and attributes bare
        let form = Owner { folder: "Documents".into(), name: "Заказ".into(), part: "Form:ФормаДокумента".into() };
        assert!(labels(&at("\tОбъект.Тов", 2, Some(&form))).contains(&"Товары"));
        let obj = Owner { folder: "Documents".into(), name: "Заказ".into(), part: "ObjectModule".into() };
        assert_eq!(labels(&at("\tЭтотОбъект.Комм", 2, Some(&obj))), ["Комментарий"]);
        assert!(labels(&at("\tКонтр", 2, Some(&obj))).contains(&"Контрагент"));
        assert_eq!(labels(&at("\tКонтрагент.И", 2, Some(&obj))), ["ИНН"]);
        // not typed: nothing invented
        assert!(at("\tНеизвестно.", 2, None).is_empty());
    }

    /// With the help of the installed platform, if there is one.
    #[test]
    fn fields_after_cast_in_a_query() {
        let ix = typed_ix();
        let text = "Текст = \"ВЫБРАТЬ\n|\tВЫРАЗИТЬ(\n|\t\tТ.Основание\n|\t\tКАК Документ.Заказ\n|\t).Ном";
        let q = query_cast(text, text.len()).expect("a cast");
        assert_eq!((q.folder.as_str(), q.name.as_str(), q.prefix.as_str()), ("Documents", "Заказ", "Ном"));
        assert_eq!(labels(&query_cast_candidates(&q, Some(&ix))), vec!["Номер"]);
        let cut = text.strip_suffix("Ном").unwrap();
        let all = query_cast(cut, cut.len()).unwrap();
        assert!(labels(&query_cast_candidates(&all, Some(&ix))).contains(&"Контрагент"), "{:?}", labels(&query_cast_candidates(&all, Some(&ix))));
        let en = "|\tCAST(T.Basis AS Document.Заказ).";
        assert_eq!(query_cast(en, en.len()).map(|q| q.folder), Some("Documents".to_string()));
        let plain = "|\tТ.Основание.Ном";
        assert!(query_cast(plain, plain.len()).is_none());
    }

    #[test]
    fn with_installed_help() {
        let Some(f) = crate::synhelp::find_hbk() else { return };
        let h = Help::load(&f).unwrap();
        let mut ix = ProjectIndex::default();
        ix.meta.insert("Catalogs".into(), vec!["Товары".into()]);
        let c = candidates(&context("\tСтрШаб").unwrap(), M, 7, Some(&ix), Some(&h), None);
        assert_eq!(c[0].insert, "СтрШаблон(");
        let c = candidates(&context("\tСписок.Доб").unwrap(), M, 7, Some(&ix), Some(&h), None);
        assert!(c.iter().any(|x| x.label == "Добавить"), "{c:?}");
        let c = candidates(&context("\tСправочники.Товары.Най").unwrap(), M, 7, Some(&ix), Some(&h), None);
        assert!(c.iter().any(|x| x.label == "НайтиПоКоду"), "{c:?}");
        let c = candidates(&context("\tХ = Новый Струк").unwrap(), M, 7, Some(&ix), Some(&h), None);
        assert!(c.iter().any(|x| x.label == "Структура"), "{c:?}");
        let c = candidates(&context("\tStrTem").unwrap(), M, 7, Some(&ix), Some(&h), None);
        assert_eq!((c[0].label.as_str(), c[0].insert.as_str(), c[0].detail.as_str()), ("StrTemplate", "StrTemplate(", "СтрШаблон"));
        let s = signature(&["StrTemplate".into()], M, 7, None, Some(&h), None).unwrap();
        assert_eq!(s.params[0].0, "Шаблон");
        let s = signature(&["СтрШаблон".into()], M, 7, None, Some(&h), None).unwrap();
        assert!(s.label.starts_with("СтрШаблон("), "{s:?}");
        assert_eq!(s.params[0].0, "Шаблон");
        let s = signature(&["Новый".into(), "Структура".into()], M, 7, None, Some(&h), None).unwrap();
        assert!(!s.params.is_empty(), "{s:?}");
        assert!(matches!(resolve(&[], "СтрШаблон", M, 7, None, Some(&h), None), Some(Target::Help(_))));
        assert!(matches!(resolve(&["Список".into()], "Добавить", M, 7, None, Some(&h), None), Some(Target::Help(_))));
        // ED-2b: the methods of the platform after an object of the project
        let ix = typed_ix();
        let c = candidates(&context("\tДок.Запис").unwrap(), T, 2, Some(&ix), Some(&h), None);
        assert!(c.iter().any(|x| x.label == "Записать"), "{c:?}");
        let c = candidates(&context("\tСтр.").unwrap(), T, 3, Some(&ix), Some(&h), None);
        assert!(c.iter().any(|x| x.label == "Цена"), "{c:?}");
        let s = signature(&["Док".into(), "Записать".into()], T, 2, Some(&ix), Some(&h), None).unwrap();
        assert!(s.label.contains("Записать"), "{s:?}");
        assert!(matches!(resolve(&["Док".into()], "Записать", T, 2, Some(&ix), Some(&h), None), Some(Target::Help(_))));
    }
}
