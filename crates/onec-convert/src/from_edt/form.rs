//! Управляемая форма: EDT Form.form (+ отделённые части) -> Ext/Form.xml Конфигуратора, по выученным
//! таблицам schema-form-rev.json. Перенос form-rev.mjs, form-rev-tpl.mjs, form-rev-raw.mjs, form-rev-85.mjs
//! (v8conv, MIT).
use super::form_paths::PathMarker;
use super::form_values::{
    choice_list_back, choice_parameters_back, command_interface, is_type_node, type_nodes, typed_back, ui_node,
};
use super::object::{format_of_project, is_extension_project, picture_transparent};
use crate::common::fs::BOM;
use crate::common::warn::warn;
use crate::to_edt::form::compat_num;
use crate::tree::parse::{parse, Attr, Element};
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

// ---- узел записи ----

#[derive(Debug, Clone)]
pub struct Dq {
    pub ns: String,
    pub local: String,
    pub pfx: Option<String>,
}

/// Узел записи Конфигуратора. text None - пустой элемент `<x/>`, Some("") - `<x></x>`;
/// raw - готовые строки отделённого файла.
#[derive(Debug, Clone)]
pub struct F {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<F>,
    pub text: Option<String>,
    pub raw: Option<Vec<String>>,
    pub dq: Option<Dq>,
}

pub fn el(name: impl Into<String>, attrs: Vec<(String, String)>, children: Vec<F>, text: Option<String>) -> F {
    F { name: name.into(), attrs, children, text, raw: None, dq: None }
}
/// Элемент с текстом; пустой текст - пустой элемент.
pub fn txt_el(name: &str, v: Option<&str>) -> F {
    el(name, vec![], vec![], v.filter(|v| !v.is_empty()).map(String::from))
}
fn a(k: &str, v: impl Into<String>) -> (String, String) {
    (k.to_string(), v.into())
}
fn kt<'a>(e: &'a Element, n: &str) -> Option<&'a str> {
    e.kid(n).map(|k| k.text.as_str())
}

// ---- схемы ----

fn load(gz: &[u8]) -> Value {
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz).read_to_string(&mut s).expect("form schema");
    serde_json::from_str(&s).expect("form schema json")
}

struct Schema {
    rev: Value,
    fwd: Value,
    /// контекст -> свойство XML -> признаки EDT
    index: HashMap<String, Vec<(String, Vec<String>)>>,
    /// признак -> лучшее известное свойство
    glob: HashMap<String, Value>,
}

impl Schema {
    fn new(rev: Value, fwd: Value) -> Schema {
        let mut index = HashMap::new();
        let mut glob = HashMap::new();
        let mut best: HashMap<String, i64> = HashMap::new();
        if let Some(ctx) = rev["ctx"].as_object() {
            for (k, c) in ctx {
                let mut by_p: Vec<(String, Vec<String>)> = Vec::new();
                if let Some(props) = c["props"].as_object() {
                    for (wf, pi) in props {
                        let p = pi["p"].as_str().unwrap_or("").to_string();
                        match by_p.iter_mut().find(|(x, _)| *x == p) {
                            Some((_, v)) => v.push(wf.clone()),
                            None => by_p.push((p, vec![wf.clone()])),
                        }
                    }
                }
                index.insert(k.clone(), by_p);
            }
            for (k, c) in ctx {
                if k.contains('#') || k.starts_with("DCS.") {
                    continue;
                }
                let n = c["n"].as_i64().unwrap_or(0);
                if let Some(props) = c["props"].as_object() {
                    for (wf, pi) in props {
                        if pi.get("rec").is_some_and(truthy) {
                            continue;
                        }
                        if best.get(wf).is_none_or(|b| *b < n) {
                            best.insert(wf.clone(), n);
                            glob.insert(wf.clone(), pi.clone());
                        }
                    }
                }
            }
        }
        Schema { rev, fwd, index, glob }
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Схема конфигурации или расширения; для внешних обработок прямая схема - form-obj.
fn schema(extension: bool, external: bool) -> &'static Schema {
    static S: [OnceLock<Schema>; 4] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let i = (extension as usize) * 2 + external as usize;
    S[i].get_or_init(|| {
        let rev = if extension {
            load(include_bytes!("../../data/schema-form-rev-ext.json.gz"))
        } else {
            load(include_bytes!("../../data/schema-form-rev.json.gz"))
        };
        let fwd = if external {
            load(include_bytes!("../../data/schema-form-obj.json.gz"))
        } else if extension {
            load(include_bytes!("../../data/schema-form-ext.json.gz"))
        } else {
            load(include_bytes!("../../data/schema-form.json.gz"))
        };
        Schema::new(rev, fwd)
    })
}

// ---- шаблоны значений (form-rev-tpl.mjs) ----

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Слоты (тексты листьев и значения атрибутов) и сигнатура без значений, как JSON.stringify в JS.
pub fn edt_sig(nodes: &[&Element]) -> (String, Vec<String>) {
    fn walk(n: &Element, slots: &mut Vec<String>, out: &mut String) {
        out.push_str("{\"n\":");
        out.push_str(&json_str(&n.name));
        let attrs: Vec<&Attr> = n
            .attrs
            .iter()
            .filter(|q| !(q.name == "xmlns" || q.name.starts_with("xmlns:")))
            .collect();
        if !attrs.is_empty() {
            out.push_str(",\"a\":[");
            for (i, q) in attrs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if q.name == "xsi:type" {
                    out.push_str(&format!("[{},{}]", json_str(&q.name), json_str(&q.value)));
                } else {
                    slots.push(q.value.clone());
                    out.push_str(&format!("[{},\"$\"]", json_str(&q.name)));
                }
            }
            out.push(']');
        }
        if !n.children.is_empty() {
            out.push_str(",\"c\":[");
            for (i, c) in n.children.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                walk(c, slots, out);
            }
            out.push(']');
        } else if n.text.is_empty() {
            out.push_str(",\"t\":\"\"");
        } else {
            slots.push(n.text.replace("\r\n", "\n"));
            out.push_str(",\"t\":\"$\"");
        }
        out.push('}');
    }
    let mut slots = Vec::new();
    let mut s = String::from("[");
    for (i, n) in nodes.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        walk(n, &mut slots, &mut s);
    }
    s.push(']');
    (s, slots)
}

fn value_key(sig: &str, slots: &[String]) -> String {
    let v = slots.join("\u{3}");
    if v.encode_utf16().count() < 80 {
        format!("{sig}\u{4}{v}")
    } else {
        format!("{sig}\u{4}*")
    }
}

fn rule_lc(x: &str) -> String {
    let mut c = x.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
fn rule_num(x: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+\.0$").unwrap());
    if R.is_match(x) { x[..x.len() - 2].to_string() } else { x.to_string() }
}

/// Шаблон + слоты -> узел записи.
pub fn fill_tpl(t: &Value, slots: &[String]) -> F {
    let val = |v: &Value, name: Option<&str>| -> String {
        match v {
            Value::Object(o) => {
                let s = o.get("s").and_then(|s| s.as_u64()).unwrap_or(0) as usize;
                let x = slots.get(s).cloned().unwrap_or_default();
                if let Some(m) = o.get("m").and_then(|m| m.as_object()) {
                    if let Some(r) = m.get(&x) {
                        return r.as_str().unwrap_or("").to_string();
                    }
                }
                if x.is_empty() {
                    return x;
                }
                let r = o.get("r").and_then(|r| r.as_str()).unwrap_or("id");
                if r == "path" {
                    warn("loss", "form-rev-unresolved-path", "EDT не хранит знак ~ неразрешённого пути: пути записаны как разрешённые");
                    return x;
                }
                let out = match r {
                    "c" => o.get("c").and_then(|c| c.as_str()).unwrap_or("").to_string(),
                    "lc" => rule_lc(&x),
                    "num" => rule_num(&x),
                    "ref" => super::form_values::ref_back(&x),
                    _ => x.clone(),
                };
                if o.get("w").is_some_and(truthy) && name != Some("xr:LoadTransparent") {
                    warn("guess", "form-rev-unseen-value", &format!("{x} записано как {out}"));
                }
                out
            }
            Value::String(s) => {
                if let Some(i) = s.strip_prefix('\u{3}') {
                    let i: usize = i.parse().unwrap_or(0);
                    let g = |k: usize| slots.get(k).map(String::as_str);
                    return format!(
                        "#{}{}{}",
                        super::form_values::hex2(g(i)),
                        super::form_values::hex2(g(i + 1)),
                        super::form_values::hex2(g(i + 2))
                    );
                }
                if let Some(i) = s.strip_prefix('\u{1}') {
                    let i: usize = i.parse().unwrap_or(usize::MAX);
                    return slots.get(i).cloned().unwrap_or_default();
                }
                s.clone()
            }
            Value::Null => String::new(),
            other => other.to_string(),
        }
    };
    fn node(t: &Value, val: &dyn Fn(&Value, Option<&str>) -> String) -> F {
        let n = t["n"].as_str().unwrap_or("").to_string();
        let attrs = t["a"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|q| (q[0].as_str().unwrap_or("").to_string(), val(&q[1], None)))
                    .collect()
            })
            .unwrap_or_default();
        let c = t.get("c").and_then(|c| c.as_array());
        let children = c.map(|c| c.iter().map(|x| node(x, val)).collect()).unwrap_or_default();
        let tt = t.get("t");
        let text = match tt {
            Some(t) if c.is_none() && *t != Value::String(String::new()) => Some(val(t, Some(&n))),
            _ => None,
        };
        el(n, attrs, children, text)
    }
    node(t, &val)
}

// ---- отделённые файлы (form-rev-raw.mjs) ----

fn inner_lines(text: &str) -> Vec<String> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines: Vec<String> = t.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    if lines.is_empty() {
        return lines;
    }
    lines.remove(0);
    if lines.is_empty() {
        return lines;
    }
    let open = lines.remove(0);
    if open.trim_end().ends_with("/>") {
        return vec![];
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines.pop();
    lines
}

fn prefix_back(l: &str, pfx: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(/?)([A-Za-z_][\w.-]*)").unwrap());
    static XT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"xsi:type="([\w.-]*)(:?)"#).unwrap());
    // Имя тега без префикса получает префикс обратно (имена с ':' не трогаются).
    let mut out = String::with_capacity(l.len() + 16);
    let mut last = 0;
    for c in TAG.captures_iter(l) {
        let m = c.get(0).unwrap();
        let after = &l[m.end()..];
        let name = &c[2];
        out.push_str(&l[last..m.start()]);
        if after.starts_with(':') {
            out.push_str(m.as_str());
        } else {
            out.push_str(&format!("<{}{pfx}:{name}", &c[1]));
        }
        last = m.end();
    }
    out.push_str(&l[last..]);
    let l2 = out;
    let mut out = String::with_capacity(l2.len() + 16);
    let mut last = 0;
    for c in XT.captures_iter(&l2) {
        let m = c.get(0).unwrap();
        out.push_str(&l2[last..m.start()]);
        if &c[2] == ":" {
            out.push_str(m.as_str());
        } else {
            out.push_str(&format!("xsi:type=\"{pfx}:{}", &c[1]));
        }
        last = m.end();
    }
    out.push_str(&l2[last..]);
    out
}

const FONT_ORDER: &[&str] = &["faceName", "height", "bold", "italic", "underline", "strikeout", "kind", "scale"];
fn configurator_mxl(l: &str) -> String {
    static FONT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\t*<mxl:font )([^>]*?)(/?>)$").unwrap());
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(\w+)="[^"]*""#).unwrap());
    let out = l.replacen(" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\">", ">", 1);
    match FONT.captures(&out) {
        Some(c) => {
            let mut at: Vec<(String, String)> =
                ATTR.captures_iter(&c[2]).map(|x| (x[1].to_string(), x[0].to_string())).collect();
            let rank = |n: &str| FONT_ORDER.iter().position(|x| *x == n).map_or(99, |i| i + 1);
            at.sort_by_key(|(n, _)| rank(n));
            format!("{}{}{}", &c[1], at.into_iter().map(|x| x.1).collect::<Vec<_>>().join(" "), &c[3])
        }
        None => out,
    }
}

/// Отделённый файл -> готовые строки элемента `name` на глубине `depth`.
fn raw_file(kind: &str, name: &str, text: &str, depth: usize) -> F {
    static D: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bd(\d+)p(\d+)([:=])").unwrap());
    let pfx = match kind {
        "mxl" => "mxl",
        _ => "dcsset",
    };
    let mut lines: Vec<String> = inner_lines(text)
        .iter()
        .map(|l| {
            let l = prefix_back(l, pfx);
            D.replace_all(&l, |c: &regex::Captures| {
                format!("d{}p{}{}", c[1].parse::<usize>().unwrap_or(0) + depth, &c[2], &c[3])
            })
            .into_owned()
        })
        .collect();
    if kind == "mxl" {
        for l in lines.iter_mut() {
            *l = configurator_mxl(l);
        }
    }
    let mut node = el(name, vec![], vec![], None);
    node.raw = Some(lines);
    if kind == "mxl" {
        node.attrs = vec![
            a("xmlns:mxl", "http://v8.1c.ru/8.2/data/spreadsheet"),
            a("xsi:type", "mxl:SpreadsheetDocument"),
        ];
    }
    node
}

// ---- 8.5 (form-rev-85.mjs) ----

fn feature(name: &str, value: &str) -> Element {
    Element {
        name: name.into(),
        local: name.into(),
        text: value.into(),
        ..Default::default()
    }
}

/// 2.20: a table's ShowCommandBar=Auto exists since 8.5 only (EDT writes it as showCommandBarNeedDereferenced
/// in a project of an older mode too); the platform of the project's mode keeps the default, so it is not written.
fn drop_auto_command_bar(n: &mut Element) {
    let before = n.children.len();
    n.children.retain(|c| !(c.local == "showCommandBarNeedDereferenced" && c.text == "true"));
    if n.children.len() != before {
        warn("loss", "form-show-command-bar-auto", "ShowCommandBar=Auto таблицы есть только с 8.5: в формате 2.20 не пишется");
    }
    for c in n.children.iter_mut() {
        drop_auto_command_bar(c);
    }
}

fn unfold85(n: &mut Element) {
    let mut i = 0;
    while i < n.children.len() {
        let c = &mut n.children[i];
        if c.local == "editMode" && c.text == "Auto" && c.children.is_empty() {
            c.text = "EnterOnInput".into();
            n.children.insert(i + 1, feature("autoEditMode", "true"));
            i += 2;
            continue;
        }
        if c.local == "showCommandBarNeedDereferenced" && c.text == "true" {
            n.children[i] = feature("showCommandBar", "auto");
            i += 1;
            continue;
        }
        unfold85(&mut n.children[i]);
        i += 1;
    }
}

// ---- режимы (modes.mjs) ----

/// 2.20 / 8.3.16: the mode where EDT keeps Behavior=Usual of a usual group as Auto (to_edt::form USUAL_AS_AUTO_MODE).
const USUAL_AS_AUTO_MODE: i64 = 220 * 100_000_000 + 8_003_016;

fn format_num(f: &str) -> i64 {
    let mut it = f.split('.').map(|x| x.parse::<i64>().unwrap_or(0));
    it.next().unwrap_or(0) * 100 + it.next().unwrap_or(0)
}
fn format_for(compat: i64) -> &'static str {
    if compat >= 8005000 { "2.21" } else { "2.20" }
}
fn mode_key_num(key: &str) -> i64 {
    match key.find('/') {
        None => {
            let c = compat_num(key);
            format_num(format_for(c)) * 100_000_000 + c
        }
        Some(i) => format_num(&key[..i]) * 100_000_000 + compat_num(&key[i + 1..]),
    }
}
fn pick_mode(modes: &Map<String, Value>, project: i64) -> Option<Value> {
    let mut best: Option<(i64, i64, &Value)> = None;
    for (m, v) in modes {
        if m == "?" {
            continue;
        }
        let n = mode_key_num(m);
        let d = (n - project).abs();
        if best.is_none_or(|(bd, bn, _)| d < bd || (d == bd && n < bn)) {
            best = Some((d, n, v));
        }
    }
    best.map(|b| b.2.clone())
}

// ---- преобразователь ----

const NOT_PROPS: &[&str] = &[
    "name", "id", "items", "extinfo", "type", "handlers", "columns", "additionalcolumns", "attributes", "formcommands",
    "parameters", "commandinterface", "contextmenu", "extendedtooltip", "autocommandbar", "searchstringaddition",
    "viewstatusaddition", "searchcontroladdition", "autotable", "formatted",
];
const STRUCT_TAGS: &[&str] = &[
    "ChildItems", "Events", "ContextMenu", "ExtendedTooltip", "AutoCommandBar", "SearchStringAddition",
    "ViewStatusAddition", "SearchControlAddition", "Columns", "Settings", "Table",
];
const COMPANION: &[(&str, &str)] = &[
    ("ContextMenu", "contextMenu"),
    ("ExtendedTooltip", "extendedTooltip"),
    ("AutoCommandBar", "autoCommandBar"),
    ("SearchStringAddition", "searchStringAddition"),
    ("ViewStatusAddition", "viewStatusAddition"),
    ("SearchControlAddition", "searchControlAddition"),
];
const CALL_MARK: char = '\u{1}';

fn companion(n: &str) -> Option<&'static str> {
    COMPANION.iter().find(|(x, _)| *x == n).map(|x| x.1)
}

struct Ctx {
    depth: usize,
    dir: PathBuf,
    attr_name: String,
    extension: bool,
}
impl Ctx {
    fn extra(&self, p: &str) -> Option<String> {
        let mut f = self.dir.clone();
        for s in p.split('/') {
            f.push(s);
        }
        std::fs::read(f).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

enum PropOut {
    Attr(String, String),
    Nodes(Vec<F>),
}

/// Внедряемые прямым конвертером свойства контекста: (ключ, значение) и признак EDT ключа (имя без префикса, нижний регистр).
struct Injected {
    list: Vec<(String, Value)>,
    lower: Vec<String>,
}

struct Conv<'s> {
    s: &'s Schema,
    project_mode: i64,
    /// the configuration's own mode is USUAL_AS_AUTO_MODE (an extension's mode does not count: ST-33, EDT's export
    /// of an extension in 8.3.16 keeps its usual groups Auto)
    usual_as_auto: bool,
    v85: bool,
    inject_cache: RefCell<HashMap<String, std::rc::Rc<Injected>>>,
}

impl<'s> Conv<'s> {
    fn ctx(&self, key: &str) -> Option<&'s Value> {
        self.s.rev["ctx"].get(key)
    }

    fn miss(&self, what: &str) {
        warn("drop", "form-rev-gap", what);
    }

    fn abs_of(&self, pi: &'s Value) -> Option<&'s Value> {
        if self.v85 {
            if let Some(v) = pi.get("abs85") {
                return Some(v).filter(|v| !v.is_null());
            }
        }
        pi.get("abs").filter(|v| !v.is_null())
    }

    fn injected_of(&self, key: &str) -> std::rc::Rc<Injected> {
        if let Some(v) = self.inject_cache.borrow().get(key) {
            return v.clone();
        }
        let f = &self.s.fwd[key];
        let mut out: Vec<(String, Value)> = f["inject"]
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        if let Some(im) = f["injectModes"].as_object() {
            for (k, modes) in im {
                let v = modes.as_object().and_then(|m| pick_mode(m, self.project_mode)).filter(truthy);
                match (v, out.iter().position(|(x, _)| x == k)) {
                    (Some(v), Some(i)) => out[i].1 = v,
                    (Some(v), None) => out.push((k.clone(), v)),
                    (None, Some(i)) => {
                        out.remove(i);
                    }
                    (None, None) => {}
                }
            }
        }
        let lower = out.iter().map(|(k, _)| k[k.find(':').map_or(0, |i| i + 1)..].to_lowercase()).collect();
        let r = std::rc::Rc::new(Injected { list: out, lower });
        self.inject_cache.borrow_mut().insert(key.to_string(), r.clone());
        r
    }

    fn inject_key(&self, key: &str, wf: &str) -> Option<String> {
        let inj = self.injected_of(key);
        inj.lower.iter().position(|l| l == wf).map(|i| inj.list[i].0.clone())
    }

    fn injects(&self, key: &str, wf: &str) -> bool {
        self.inject_key(key, wf).is_some()
    }

    fn is_inject_const(&self, key: &str, wf: &str, ns: &[&Element]) -> bool {
        let Some(k) = self.inject_key(key, wf) else { return false };
        if ns.len() != 1 {
            return false;
        }
        fn eq(t: &Value, n: &Element) -> bool {
            let tc = t["children"].as_array().map(Vec::as_slice).unwrap_or(&[]);
            t["name"].as_str() == Some(n.name.as_str())
                && tc.len() == n.children.len()
                && tc.iter().zip(&n.children).all(|(c, x)| eq(c, x))
                && (!tc.is_empty() || t["text"].as_str().unwrap_or("") == n.text)
                && t["attrs"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().enumerate().all(|(i, q)| {
                    n.attrs.get(i).is_some_and(|x| Some(x.name.as_str()) == q[0].as_str() && Some(x.value.as_str()) == q[1].as_str())
                })
        }
        let inj = self.injected_of(key);
        let iv = &inj.list.iter().find(|(x, _)| *x == k).unwrap().1;
        eq(iv.get("sample").unwrap_or(iv), ns[0])
    }

    fn writes(&self, pi: &Value, ns: &[&Element], key: &str, wf: &str) -> bool {
        if !self.injects(key, wf) || !self.is_inject_const(key, wf, ns) {
            return true;
        }
        let (sig, slots) = edt_sig(ns);
        let has = &pi["has"];
        let v = has.get(value_key(&sig, &slots)).or_else(|| has.get(format!("{sig}\u{4}*")));
        v.is_some_and(truthy)
    }

    fn prop_nodes(&self, key: &str, wf: &str, pi: &Value, ns: &[&Element], ctx: &mut Ctx) -> PropOut {
        let p = pi["p"].as_str().unwrap_or("");
        let e0 = ns[0];
        if pi.get("attr").is_some_and(truthy) {
            return PropOut::Attr(p.into(), e0.text.clone());
        }
        if is_type_node(e0) {
            return PropOut::Nodes(vec![type_nodes(&self.s.rev["types"], p, e0)]);
        }
        if ns.len() == 1 {
            if let Some(ui) = ui_node(p, e0) {
                return PropOut::Nodes(vec![ui]);
            }
        }
        if p == "ChoiceList" && ns.iter().all(|n| n.kid("value").is_some()) {
            return PropOut::Nodes(vec![choice_list_back(p, ns)]);
        }
        if p == "ChoiceParameters" {
            return PropOut::Nodes(vec![choice_parameters_back(p, ns)]);
        }
        if p == "Parameter" && ns.len() == 1 && e0.attr("type") == Some("core:TypeDescriptionValue") {
            let empty = Element::default();
            let mut t = type_nodes(&self.s.rev["types"], p, e0.kid("value").unwrap_or(&empty));
            t.attrs.insert(0, a("xsi:type", "v8:TypeDescription"));
            return PropOut::Nodes(vec![t]);
        }
        if p == "Parameter" && ns.len() == 1 && e0.attr("type") == Some("core:ReferenceValue") {
            return PropOut::Nodes(vec![el(p, vec![a("xsi:type", "xr:MDObjectRef")], vec![], kt(e0, "value").map(String::from))]);
        }
        if wf == "orderexpression" && key.starts_with("DCS.") {
            let common = |n: &str, v: &str| {
                el(n, vec![a("xmlns", "http://v8.1c.ru/8.1/data-composition-system/common")], vec![], Some(v.into()))
            };
            return PropOut::Nodes(
                ns.iter()
                    .map(|n| {
                        el(
                            p,
                            vec![],
                            vec![
                                common("expression", kt(n, "expression").unwrap_or("")),
                                common("orderType", kt(n, "orderType").unwrap_or("Asc")),
                                common("autoOrder", kt(n, "autoOrder").unwrap_or("false")),
                            ],
                            None,
                        )
                    })
                    .collect(),
            );
        }
        if p == "Action" && ns.len() == 1 && e0.text.starts_with(CALL_MARK) {
            return PropOut::Nodes(vec![txt_el(p, Some(&e0.text))]);
        }
        if pi.get("rec").is_some_and(truthy) {
            return PropOut::Nodes(ns.iter().map(|n| self.record(pi, n, ctx)).collect());
        }
        let tpl = &pi["tpl"];
        if pi.get("flat").is_some_and(truthy) {
            let mut out = Vec::new();
            for n in ns {
                let (sig, slots) = edt_sig(&[n]);
                match tpl.get(&sig) {
                    Some(t) => out.push(fill_tpl(t, &slots)),
                    None => self.miss(&format!("{key} {wf} flat")),
                }
            }
            return PropOut::Nodes(out);
        }
        if let Some(rep) = pi.get("rep").filter(|r| !r.is_null()) {
            let mut items = Vec::new();
            for n in ns {
                let (sig, slots) = edt_sig(&[n]);
                match tpl.get(&sig) {
                    Some(t) => items.push(fill_tpl(t, &slots)),
                    None => {
                        self.miss(&format!("{key} {wf} rep"));
                        return PropOut::Nodes(vec![]);
                    }
                }
            }
            let attrs = rep["a"]
                .as_array()
                .map(|v| v.iter().map(|q| (q[0].as_str().unwrap_or("").into(), q[1].as_str().unwrap_or("").into())).collect())
                .unwrap_or_default();
            return PropOut::Nodes(vec![el(rep["n"].as_str().unwrap_or(""), attrs, items, None)]);
        }
        let (sig, slots) = edt_sig(ns);
        if let Some(t) = tpl.get(&sig) {
            return PropOut::Nodes(vec![fill_tpl(t, &slots)]);
        }
        if ns.len() == 1 && e0.children.is_empty() {
            // a value no learned sample had (visible=false of a field, changeRowSet=false of a table): a plain value
            // is written as it is, under the property's XML name; reported as a guess, not as dropped
            warn("guess", "form-rev-plain-value", &format!("{key} {wf}={}", e0.text));
            return PropOut::Nodes(vec![txt_el(p, Some(&e0.text))]);
        }
        self.miss(&format!("{key} {wf}"));
        PropOut::Nodes(vec![])
    }

    /// Запись схемы компоновки (поле, параметр ...): её вид даёт атрибуты элемента.
    fn record(&self, pi: &Value, n: &Element, ctx: &mut Ctx) -> F {
        let k = self.s.rev["dcsKinds"].get(format!("{}|{}", n.local, n.attr("type").unwrap_or("-")));
        let mut n = n.clone();
        for c in n.children.iter_mut() {
            if c.local == "orderExpressions" {
                c.local = "orderExpression".into();
                c.name = "orderExpression".into();
            }
        }
        let p = pi["p"].as_str().unwrap_or("");
        let short = p.split_once(':').filter(|(pre, _)| pre.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).map_or(p, |x| x.1);
        let tag = k.and_then(|k| k["n"].as_str()).unwrap_or(p);
        let mut node = self.body(&format!("DCS.{short}"), tag, &n, None, ctx, true);
        let mut attrs: Vec<(String, String)> = k
            .and_then(|k| k["a"].as_array())
            .map(|v| v.iter().map(|q| (q[0].as_str().unwrap_or("").into(), q[1].as_str().unwrap_or("").into())).collect())
            .unwrap_or_default();
        attrs.append(&mut node.attrs);
        node.attrs = attrs;
        if n.local == "availableValues" {
            if let Some(val) = n.kid("value") {
                if let Some(at) = node.children.iter().position(|c| c.name == "dcssch:value") {
                    if let Some(t) = typed_back("dcssch:value", val) {
                        node.children[at] = t;
                    }
                }
            }
        }
        if n.local == "parameters" {
            let tname = n
                .kids_named("values")
                .find(|v| v.attr("type") == Some("core:TypeValue"))
                .and_then(|tv| kt(tv, "value"))
                .filter(|t| !t.is_empty());
            if let Some(tname) = tname.filter(|t| !t.contains('.')) {
                if let Some(vi) = node.children.iter().position(|c| c.name == "dcssch:value") {
                    let mut v = el("dcssch:value", vec![a("xsi:type", "v8:Type")], vec![], None);
                    v.dq = Some(Dq { ns: "http://v8.1c.ru/8.2/data/types".into(), local: tname.into(), pfx: None });
                    node.children[vi] = v;
                }
            }
        }
        node
    }

    /// Порядок событий: обработчики элемента и extInfo вперемешку, как пишет Конфигуратор.
    fn events_node(&self, key: &str, e: &Element, ext: Option<&Element>) -> Option<F> {
        let av: Vec<&Element> = e.kids_named("handlers").collect();
        let bv: Vec<&Element> = ext.map(|x| x.kids_named("handlers").collect()).unwrap_or_default();
        if av.is_empty() && bv.is_empty() {
            return None;
        }
        // the order of the form's kind (its extInfo type: a catalog's, a document's form...) where it was learned,
        // else the common one, which puts some events of an object form apart (OnClose before BeforeWriteAtServer)
        let typed = ext.and_then(|x| x.attr("type")).and_then(|t| self.ctx(&format!("{key}#{t}"))).and_then(|c| c["evOrder"].as_array());
        let order: Vec<&str> = typed
            .or_else(|| self.ctx(key).and_then(|c| c["evOrder"].as_array()))
            .map(|v| v.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let pos = |h: &Element| kt(h, "event").and_then(|ev| order.iter().position(|o| *o == ev));
        let ranks = |list: &[&Element]| -> Vec<i64> {
            let mut prev = -1i64;
            list.iter()
                .map(|h| {
                    if let Some(k) = pos(h) {
                        prev = k as i64;
                    }
                    prev
                })
                .collect()
        };
        let (ra, rb) = (ranks(&av), ranks(&bv));
        let mut out = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < av.len() || j < bv.len() {
            if j >= bv.len() || (i < av.len() && ra[i] <= rb[j]) {
                if !bv.is_empty() && pos(av[i]).is_none() {
                    warn("guess", "form-rev-event-order", &format!("{key}: {} поставлено после соседа в EDT", kt(av[i], "event").unwrap_or("")));
                }
                out.push(av[i]);
                i += 1;
            } else {
                if !av.is_empty() && pos(bv[j]).is_none() {
                    warn("guess", "form-rev-event-order", &format!("{key}: {} поставлено после соседа в EDT", kt(bv[j], "event").unwrap_or("")));
                }
                out.push(bv[j]);
                j += 1;
            }
        }
        Some(el(
            "Events",
            vec![],
            out.iter()
                .map(|h| {
                    let mut at = vec![a("name", kt(h, "event").unwrap_or(""))];
                    if h.attr("type") == Some("form:EventHandlerExtension") {
                        at.push(a("callType", kt(h, "callType").unwrap_or("Before")));
                    }
                    el("Event", at, vec![], kt(h, "name").map(String::from))
                })
                .collect(),
            None,
        ))
    }

    fn settings_node(&self, key: &str, e: &Element, ext: Option<&Element>, ctx: &mut Ctx) -> Option<F> {
        let xsi = ext.and_then(|x| x.attr("type"));
        let name = kt(e, "name").unwrap_or("");
        match xsi {
            Some("form:DynamicListExtInfo") => {
                let mut n = self.body(&format!("{key}.Settings[DynamicList]"), "Settings", ext.unwrap(), None, ctx, true);
                n.attrs.insert(0, a("xsi:type", "DynamicList"));
                Some(n)
            }
            Some("form:ValueListExtInfo") => {
                let t = ext.unwrap().kids_named("itemValueType").next();
                let has_t = t.is_some_and(|t| !t.children.is_empty());
                // 8.5 writes no empty Settings of a value list
                let v85 = super::object::target_format().as_str() >= "2.21";
                if !has_t && (v85 || e.kids_named("columns").next().is_some() || (ctx.extension && kt(e, "savedData") == Some("true"))) {
                    return None;
                }
                let mut n = if has_t { type_nodes(&self.s.rev["types"], "Settings", t.unwrap()) } else { el("Settings", vec![], vec![], None) };
                n.attrs = vec![a("xsi:type", "v8:TypeDescription")];
                Some(n)
            }
            Some("form:SpreadsheetDocumentExtInfo") => ctx
                .extra(&format!("Attributes/{name}/ExtInfo/SpreadsheetData.mxlx"))
                .map(|raw| raw_file("mxl", "Settings", &raw, ctx.depth)),
            Some(x @ ("form:GraphicalSchemeExtInfo" | "form:PlannerExtInfo")) if !ext.unwrap().children.is_empty() => {
                warn("drop", "form-rev-not-ported", &format!("{key}: {x} пока не переносится"));
                None
            }
            Some(x) if x.ends_with("ChartExtInfo") && !ext.unwrap().children.is_empty() => {
                warn("drop", "form-rev-not-ported", &format!("{key}: {x} пока не переносится"));
                None
            }
            _ => None,
        }
    }

    /// Один элемент XML по узлу EDT; `as_settings` - дети extInfo становятся уровнем элемента.
    fn body(&self, key: &str, tag: &str, e: &Element, kind: Option<&Kind>, ctx: &mut Ctx, as_settings: bool) -> F {
        static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^>]*>").unwrap());
        static CHART_ADD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(Chart|GanttChart)Field>Table>\w+Addition$").unwrap());
        let rkey = if self.ctx(key).is_some() { key.to_string() } else { TABLE.replace(key, "Table>").into_owned() };
        let c = self.ctx(&rkey);
        let ext = if as_settings { None } else { e.kid("extInfo") };
        let mut attrs: Vec<(String, String)> = Vec::new();
        let empty_by: Vec<(String, Vec<String>)> = Vec::new();
        let by_p = self.s.index.get(&rkey).unwrap_or(&empty_by);
        let depth = ctx.depth;
        ctx.depth = depth + 1;
        let name = kt(e, "name");
        if !as_settings {
            attrs.push(a("name", name.unwrap_or("")));
            let id = kt(e, "id").or(if key == "Attribute" { Some("0") } else { None });
            if let Some(id) = id {
                attrs.push(a("id", id));
            }
        }
        let Some(c) = c else {
            self.miss(&format!("ctx {key}"));
            ctx.depth = depth;
            return el(tag, attrs, vec![], None);
        };
        let cx = ext.and_then(|x| x.attr("type")).and_then(|t| self.ctx(&format!("{rkey}#{t}")));
        let mut done: HashSet<String> = HashSet::new();
        let mut out: Vec<F> = Vec::new();
        let mut by_feature: Vec<(String, Vec<&Element>)> = Vec::new();
        for src in [Some(e), ext].into_iter().flatten() {
            for k in &src.children {
                let f = k.local.to_lowercase();
                match by_feature.iter_mut().find(|(x, _)| *x == f) {
                    Some((_, v)) => v.push(k),
                    None => by_feature.push((f, vec![k])),
                }
            }
        }
        let feat = |wf: &str| -> Vec<&Element> {
            by_feature.iter().find(|(x, _)| x == wf).map(|x| x.1.clone()).unwrap_or_default()
        };
        let emit_feature = |this: &Self, wf: &str, pi: &Value, alt: &Value, ctx: &mut Ctx, attrs: &mut Vec<(String, String)>, out: &mut Vec<F>| {
            let p = pi["p"].as_str().unwrap_or("");
            if wf == "enabled" && CHART_ADD.is_match(key) {
                return;
            }
            let ns = feat(wf);
            // the reverse of to_edt USUAL_AS_AUTO_MODE: in 2.20/8.3.16 EDT writes every usual group's Behavior=Usual
            // as behavior=Auto (15 417 of 15 417 groups of УТ 11)
            if this.usual_as_auto && p == "Behavior" && key.starts_with("UsualGroup") && ns.len() == 1 && ns[0].text == "Auto" {
                out.push(txt_el(p, Some("Usual")));
                return;
            }
            if !ns.is_empty() {
                if !this.writes(pi, &ns, key, wf) {
                    return;
                }
                let mut r = this.prop_nodes(key, wf, pi, &ns, ctx);
                if matches!(&r, PropOut::Nodes(v) if v.is_empty()) && !std::ptr::eq(alt, pi) && !alt.is_null() {
                    r = this.prop_nodes(key, wf, alt, &ns, ctx);
                }
                match r {
                    PropOut::Attr(k, v) => attrs.push((k, v)),
                    PropOut::Nodes(v) => out.extend(v),
                }
            } else if (p == "RepostOnWrite" && ctx.extension)
                || (p == "CheckBoxType" && feat("threestate").first().is_some_and(|x| x.text == "true"))
            {
                // not written
            } else if this.injects(key, wf) {
                let ab = this.abs_of(pi);
                let emf = this.s.fwd[key]["emfDefault"]
                    .get(p)
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .or_else(|| ab.and_then(|ab| ab["t"].as_str()).map(String::from))
                    // a chart field's width EDT does not write is EMF's 0, and EDT exports it so (ST-33): the
                    // width the XML leaves out is 50, which EDT writes
                    .or_else(|| (p == "Width" && key.starts_with("ChartField")).then(|| "0".to_string()));
                if let Some(emf) = emf {
                    if pi.get("attr").is_some_and(truthy) {
                        attrs.push((p.into(), emf));
                    } else if ab.is_some_and(|ab| ab["t"].as_str() == Some(emf.as_str())) {
                        out.push(abs_node(ab.unwrap()));
                    } else {
                        out.push(txt_el(p, Some(&emf)));
                    }
                }
            } else if let Some(ab) = this.abs_of(pi) {
                if pi.get("attr").is_some_and(truthy) {
                    attrs.push((p.into(), ab["t"].as_str().unwrap_or("").into()));
                } else {
                    out.push(abs_node(ab));
                }
            }
        };
        let emit_prop = |this: &Self, p: &str, ctx: &mut Ctx, attrs: &mut Vec<(String, String)>, out: &mut Vec<F>| {
            if let Some((_, wfs)) = by_p.iter().find(|(x, _)| x == p) {
                for wf in wfs {
                    let base = &c["props"][wf.as_str()];
                    let pi = cx.and_then(|cx| cx["props"].get(wf.as_str())).unwrap_or(base);
                    emit_feature(this, wf, pi, base, ctx, attrs, out);
                }
            }
        };
        let mut order: Vec<String> =
            c["order"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let has = |o: &Vec<String>, n: &str| o.iter().any(|x| x == n);
        if !has(&order, "Events")
            && (e.kids_named("handlers").next().is_some() || ext.is_some_and(|x| x.kids_named("handlers").next().is_some()))
        {
            order.push("Events".into());
        }
        if !has(&order, "ChildItems") && e.kids_named("items").next().is_some() {
            order.push("ChildItems".into());
        }
        if !has(&order, "Parameter") && e.kid("parameter").is_some() {
            if let Some(i) = order.iter().position(|x| x == "CommandName") {
                order.insert(i + 1, "Parameter".into());
            }
        }
        for (n, f) in COMPANION {
            if !has(&order, n) && (e.kid(f).is_some() || ext.is_some_and(|x| x.kid(f).is_some())) {
                order.push(n.to_string());
            }
        }
        for n in &order {
            let n = n.as_str();
            if n == "Type" {
                if let Some(t) = kind.and_then(|k| k.ty.as_deref()) {
                    out.push(txt_el("Type", Some(t)));
                    continue;
                }
            }
            match n {
                "Events" => {
                    if let Some(ev) = self.events_node(key, e, ext) {
                        out.push(ev);
                    }
                    continue;
                }
                "ChildItems" => {
                    let items: Vec<&Element> = e.kids_named("items").collect();
                    if !items.is_empty() {
                        ctx.depth += 1;
                        let ch = items.iter().map(|i| self.item(i, ctx)).collect();
                        ctx.depth -= 1;
                        out.push(el("ChildItems", vec![], ch, None));
                    }
                    continue;
                }
                _ => {}
            }
            if let Some(f) = companion(n) {
                if let Some(ce) = e.kid(f).or_else(|| ext.and_then(|x| x.kid(f))) {
                    out.push(self.body(&format!("{key}>{n}"), n, ce, None, ctx, false));
                }
                continue;
            }
            if n == "Table" {
                if let Some(ce) = ext.and_then(|x| x.kid("autoTable")) {
                    let mut t = self.body(&format!("{key}>Table"), "Table", ce, None, ctx, false);
                    let dp = e.kid("dataPath").and_then(|d| kt(d, "segments"));
                    if let Some(dp) = dp.filter(|d| !d.is_empty()) {
                        if !t.children.iter().any(|x| x.name == "DataPath") {
                            let at = t.children.iter().position(|x| STRUCT_TAGS.contains(&x.name.as_str())).unwrap_or(t.children.len());
                            t.children.insert(at, txt_el("DataPath", Some(dp)));
                        }
                    }
                    out.push(t);
                }
                continue;
            }
            if key == "Form" {
                match n {
                    "Attributes" => {
                        let l = self.list("Attribute", "Attributes", &e.kids_named("attributes").collect::<Vec<_>>(), ctx);
                        out.push(l.unwrap_or_else(|| el("Attributes", vec![], vec![], None)));
                        continue;
                    }
                    "Commands" => {
                        if let Some(l) = self.list("Command", "Commands", &e.kids_named("formCommands").collect::<Vec<_>>(), ctx) {
                            out.push(l);
                        }
                        continue;
                    }
                    "Parameters" => {
                        if let Some(l) = self.list("Parameter", "Parameters", &e.kids_named("parameters").collect::<Vec<_>>(), ctx) {
                            out.push(l);
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            match n {
                "CommandInterface" => {
                    if let Some(x) = e.kid("commandInterface").and_then(command_interface) {
                        out.push(x);
                    }
                    continue;
                }
                "Settings" => {
                    if let Some(s) = self.settings_node(key, e, ext, ctx) {
                        out.push(s);
                    }
                    continue;
                }
                "ListSettings" => {
                    let raw = ctx.extra(&format!("Attributes/{}/ExtInfo/ListSettings.dcss", ctx.attr_name));
                    out.push(match raw {
                        Some(r) => raw_file("dcss", "ListSettings", &r, ctx.depth),
                        None => el("ListSettings", vec![], vec![], None),
                    });
                    continue;
                }
                "Columns" => {
                    if let Some(l) = self.columns(key, e, ctx) {
                        out.push(l);
                    }
                    continue;
                }
                "Parameter" => {
                    let pe = [Some(e), ext].into_iter().flatten().flat_map(|q| q.kids_named("parameter")).next();
                    if let Some(pe) = pe {
                        if pe.attr("type") == Some("core:ReferenceValue") {
                            out.push(el("Parameter", vec![a("xsi:type", "xr:MDObjectRef")], vec![], kt(pe, "value").map(String::from)));
                            done.insert(n.into());
                            continue;
                        }
                        if pe.attr("type") == Some("core:TypeDescriptionValue") {
                            let empty = Element::default();
                            let mut tn = type_nodes(&self.s.rev["types"], "Parameter", pe.kid("value").unwrap_or(&empty));
                            tn.attrs.insert(0, a("xsi:type", "v8:TypeDescription"));
                            out.push(tn);
                            done.insert(n.into());
                            continue;
                        }
                    }
                }
                _ => {}
            }
            if done.contains(n) {
                continue;
            }
            done.insert(n.into());
            if n == "Title" && e.kids_named("title").next().is_none() {
                let fm = [Some(e), ext].into_iter().flatten().flat_map(|q| q.kids_named("formatted")).next();
                if let Some(fm) = fm {
                    out.push(el("Title", vec![a("formatted", fm.text.clone())], vec![], None));
                    done.insert("Formatted".into());
                    continue;
                }
            }
            emit_prop(self, n, ctx, &mut attrs, &mut out);
        }
        if key.starts_with("GraphicalSchemaField") {
            for n in out.iter_mut().filter(|n| n.name == "CommandSet") {
                for c in n.children.iter_mut() {
                    let back = match c.text.as_deref() {
                        Some("AlignHLeft") => Some("AlignLeft"),
                        Some("AlignHCenter") => Some("AlignCenter"),
                        Some("AlignHRight") => Some("AlignRight"),
                        _ => None,
                    };
                    if let Some(b) = back {
                        c.text = Some(b.into());
                    }
                }
            }
        }
        let known = |p: &str| has(&order_learned(c), p);
        for (p, _) in by_p {
            if !done.contains(p) && !known(p) {
                emit_prop(self, p, ctx, &mut attrs, &mut out);
            }
        }
        if !as_settings && key != "Attribute" && key != "Parameter" {
            let mut seen: HashSet<String> = HashSet::new();
            for src in [Some(e), ext].into_iter().flatten() {
                for k in &src.children {
                    let wf = k.local.to_lowercase();
                    if seen.contains(&wf) || c["props"].get(&wf).is_some() || NOT_PROPS.contains(&wf.as_str()) {
                        continue;
                    }
                    if wf == "parameter" && done.contains("Parameter") {
                        continue;
                    }
                    if self.injects(key, &wf) && self.is_inject_const(key, &wf, &feat(&wf)) {
                        continue;
                    }
                    let Some(g) = self.s.glob.get(&wf) else {
                        seen.insert(wf);
                        warn("drop", "form-rev-unknown-feature", &format!("{key}: {} (свойство не выучено)", k.local));
                        continue;
                    };
                    seen.insert(wf.clone());
                    let before = out.len();
                    emit_feature(self, &wf, g, g, ctx, &mut attrs, &mut out);
                    if out.len() > before {
                        warn("guess", "form-rev-unseen-property", &format!("{key}: {} поставлено перед структурой", g["p"].as_str().unwrap_or("")));
                    }
                    let added: Vec<F> = out.drain(before..).collect();
                    let at = out.iter().position(|x| STRUCT_TAGS.contains(&x.name.as_str())).unwrap_or(out.len());
                    for (i, x) in added.into_iter().enumerate() {
                        out.insert(at + i, x);
                    }
                }
            }
        }
        if let Some(fi) = out.iter().position(|x| x.name == "Formatted") {
            let fm = out.remove(fi);
            if let Some(t) = out.iter_mut().find(|x| x.name == "Title") {
                t.attrs.push(a("formatted", fm.text.unwrap_or_default()));
            }
        }
        if key.ends_with(">ExtendedTooltip") {
            if let Some(t) = out.iter_mut().find(|x| x.name == "Title") {
                if !t.attrs.iter().any(|(k, _)| k == "formatted") {
                    t.attrs.push(a("formatted", "false"));
                }
            }
        }
        let aorder: Vec<&str> = c["attrOrder"].as_array().map(|v| v.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        let rank = |k: &str| aorder.iter().position(|x| *x == k).unwrap_or(1_000_000);
        attrs.sort_by_key(|(k, _)| rank(k));
        ctx.depth = depth;
        el(tag, attrs, out, None)
    }

    fn columns(&self, key: &str, e: &Element, ctx: &mut Ctx) -> Option<F> {
        if key != "Attribute" && key != "Parameter" {
            return None;
        }
        let cs: Vec<&Element> = e.kids_named("columns").collect();
        let ac: Vec<&Element> = e.kids_named("additionalColumns").collect();
        if cs.is_empty() && ac.is_empty() {
            return None;
        }
        ctx.depth += 1;
        let ck = format!("{key}.Column");
        let mut out: Vec<F> = cs.iter().map(|c| self.body(&ck, "Column", c, None, ctx, false)).collect();
        for x in ac {
            let table = x.kid("tablePath").and_then(|t| kt(t, "segments")).unwrap_or("");
            ctx.depth += 1;
            let ch = x.kids_named("columns").map(|c| self.body(&ck, "Column", c, None, ctx, false)).collect();
            ctx.depth -= 1;
            out.push(el("AdditionalColumns", vec![a("table", table)], ch, None));
        }
        ctx.depth -= 1;
        Some(el("Columns", vec![], out, None))
    }

    fn list(&self, key: &str, tag: &str, es: &[&Element], ctx: &mut Ctx) -> Option<F> {
        let ca = if key == "Attribute" { ctx.extra("ConditionalAppearance.dcssca") } else { None };
        if es.is_empty() && ca.is_none() {
            return None;
        }
        ctx.depth += 1;
        let mut out = Vec::new();
        for x in es {
            let prev = std::mem::replace(&mut ctx.attr_name, kt(x, "name").unwrap_or("").to_string());
            out.push(self.body(key, key, x, None, ctx, false));
            ctx.attr_name = prev;
        }
        if let Some(ca) = ca {
            out.push(raw_file("dcssca", "ConditionalAppearance", &ca, ctx.depth));
        }
        ctx.depth -= 1;
        Some(el(tag, vec![], out, None))
    }

    fn kind_of(&self, e: &Element) -> Kind {
        let ext_type = e.kid("extInfo").and_then(|x| x.attr("type")).unwrap_or("-");
        let k = format!(
            "{}|{}|{}",
            e.attr("type").unwrap_or("-"),
            kt(e, "type").filter(|t| !t.is_empty()).unwrap_or("-"),
            ext_type
        );
        match self.s.rev["kinds"].get(&k).and_then(|v| v.as_str()) {
            None => {
                self.miss(&format!("kind {k}"));
                Kind { key: k, tag: kt(e, "type").filter(|t| !t.is_empty()).unwrap_or("Unknown").into(), ty: None }
            }
            Some(ik) => {
                static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\w+)\[(\w+)\]$").unwrap());
                match R.captures(ik) {
                    Some(m) => Kind { key: ik.into(), tag: m[1].into(), ty: Some(m[2].into()) },
                    None => Kind { key: ik.into(), tag: ik.into(), ty: None },
                }
            }
        }
    }

    fn item(&self, e: &Element, ctx: &mut Ctx) -> F {
        let k = self.kind_of(e);
        self.body(&k.key.clone(), &k.tag.clone(), e, Some(&k), ctx, false)
    }
}

fn order_learned(c: &Value) -> Vec<String> {
    c["order"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

struct Kind {
    key: String,
    tag: String,
    ty: Option<String>,
}

fn abs_node(t: &Value) -> F {
    let c = t.get("c").and_then(|c| c.as_array());
    let children: Vec<F> = c.map(|c| c.iter().map(abs_node).collect()).unwrap_or_default();
    let text = if c.is_some_and(|c| !c.is_empty()) {
        None
    } else {
        match t.get("t") {
            Some(Value::String(s)) if s.is_empty() => None,
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Null) | None => None,
            Some(v) => Some(v.to_string()),
        }
    };
    let attrs = t["a"]
        .as_array()
        .map(|v| v.iter().map(|q| (q[0].as_str().unwrap_or("").into(), q[1].as_str().unwrap_or("").into())).collect())
        .unwrap_or_default();
    el(t["n"].as_str().unwrap_or(""), attrs, children, text)
}

// ---- запись ----

fn esc_attr(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('>', "&gt;")
        .replace('\r', "&#xD;")
        .replace('\n', "&#xA;")
        .replace('\t', "&#x9;")
}

fn write(node: &F, indent: &str, out: &mut Vec<String>) {
    let attrs: String = node.attrs.iter().map(|(k, v)| format!(" {k}=\"{}\"", esc_attr(v))).collect();
    if let Some(raw) = &node.raw {
        if raw.is_empty() {
            out.push(format!("{indent}<{}{attrs}/>", node.name));
            return;
        }
        out.push(format!("{indent}<{}{attrs}>", node.name));
        for l in raw {
            out.push(format!("{indent}{l}"));
        }
        out.push(format!("{indent}</{}>", node.name));
        return;
    }
    if node.children.is_empty() {
        match &node.text {
            None => out.push(format!("{indent}<{}{attrs}/>", node.name)),
            Some(t) => {
                let t = t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace("\r\n", "\n");
                out.push(format!("{indent}<{}{attrs}>{t}</{}>", node.name, node.name));
            }
        }
        return;
    }
    out.push(format!("{indent}<{}{attrs}>", node.name));
    let deeper = format!("{indent}\t");
    for c in &node.children {
        write(c, &deeper, out);
    }
    out.push(format!("{indent}</{}>", node.name));
}

fn fix_dynamic_names(node: &mut F, depth: usize) {
    if let Some(dq) = &node.dq {
        let pfx = dq.pfx.clone().unwrap_or_else(|| format!("d{depth}p1"));
        node.attrs.insert(0, (format!("xmlns:{pfx}"), dq.ns.clone()));
        node.text = Some(format!("{pfx}:{}", dq.local));
    }
    for c in node.children.iter_mut() {
        fix_dynamic_names(c, depth + 1);
    }
}

thread_local! {
    static PICTURES: RefCell<HashMap<String, bool>> = RefCell::new(HashMap::new());
}

fn transparent_picture(src: &Path, r: &str) -> bool {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0:[0-9a-f-]{36}$").unwrap());
    if r.starts_with("StdPicture.") {
        return true;
    }
    if ID.is_match(r) {
        warn("guess", "form-rev-picture-by-id", &format!("{r}: прозрачная, как большинство картинок по id"));
        return true;
    }
    let Some(name) = r.strip_prefix("CommonPicture.").or_else(|| {
        r.strip_prefix("CommonPicture").and_then(|x| x.char_indices().nth(1).map(|(i, _)| &x[i..]))
    }) else {
        return false;
    };
    let k = format!("{}|{name}", src.display());
    if let Some(v) = PICTURES.with(|p| p.borrow().get(&k).copied()) {
        return v;
    }
    let file = src.join("CommonPictures").join(name).join(format!("{name}.mdo"));
    let ext = is_extension_project(src);
    let v = match std::fs::read_to_string(&file) {
        Ok(t) => picture_transparent(&t, ext),
        Err(_) => ext,
    };
    PICTURES.with(|p| p.borrow_mut().insert(k, v));
    v
}

fn fix_pictures(node: &mut F, src: &Path, dir: &Path, item: &str) {
    if node.attrs.iter().any(|(k, v)| k == "xsi:type" && v == "ent:AccountType") && node.text.as_deref().is_none_or(str::is_empty) {
        node.text = Some("Active".into());
    }
    let r = node.children.iter().find(|c| c.name == "xr:Ref").and_then(|c| c.text.clone()).filter(|t| !t.is_empty());
    if let Some(r) = r {
        if let Some(lt) = node.children.iter_mut().find(|c| c.name == "xr:LoadTransparent") {
            lt.text = Some(if transparent_picture(src, &r) { "true" } else { "false" }.into());
        }
    }
    static FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\w+\.\w+$").unwrap());
    if !item.is_empty() {
        if let Some(abs) = node.children.iter_mut().find(|c| c.name == "xr:Abs") {
            let t = abs.text.clone().unwrap_or_default();
            if FILE.is_match(&t) {
                let stem = &t[..t.find('.').unwrap() + 1];
                let d = dir.join("Items").join(item);
                if let Ok(rd) = std::fs::read_dir(&d) {
                    let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                    names.sort();
                    if let Some(f) = names.into_iter().find(|x| x.starts_with(stem) && !x[stem.len()..].contains('.')) {
                        abs.text = Some(f);
                    }
                }
            }
        }
    }
    let name = node.attrs.iter().find(|(k, _)| k == "name").map(|x| x.1.clone());
    let it = name.as_deref().filter(|n| !n.is_empty()).unwrap_or(item).to_string();
    for c in node.children.iter_mut() {
        fix_pictures(c, src, dir, &it);
    }
}

fn extension_actions(node: &mut Element) {
    for c in node.children.iter_mut() {
        if c.local == "action" && c.attr("type") == Some("form:FormExtensionCommandHandlerContainer") {
            c.text = c
                .kids_named("handlers")
                .map(|h| format!("{CALL_MARK}{}{CALL_MARK}{}", kt(h, "callType").unwrap_or("Before"), kt(h, "name").unwrap_or("")))
                .collect();
            c.children.clear();
            c.attrs.retain(|a| a.local != "type" && a.name != "xsi:type");
            continue;
        }
        extension_actions(c);
    }
}

fn gantt_table_paths(node: &mut F) {
    for c in node.children.iter_mut() {
        if c.name == "GanttChartField" {
            let path = c.children.iter().find(|x| x.name == "DataPath").map(|x| x.text.clone());
            if let Some(path) = path {
                if let Some(t) = c.children.iter_mut().find(|x| x.name == "Table") {
                    if let Some(tp) = t.children.iter_mut().find(|x| x.name == "DataPath") {
                        tp.text = path;
                    }
                }
            }
        }
        gantt_table_paths(c);
    }
}

fn action_call_types(node: &mut F) {
    let mut out = Vec::with_capacity(node.children.len());
    for c in node.children.drain(..) {
        match &c.text {
            Some(t) if c.name == "Action" && t.starts_with(CALL_MARK) => {
                let parts: Vec<&str> = t.split(CALL_MARK).skip(1).collect();
                for p in parts.chunks(2) {
                    let mut x = c.clone();
                    x.attrs.push(a("callType", p[0]));
                    x.text = Some(p.get(1).copied().unwrap_or("").to_string());
                    out.push(x);
                }
            }
            _ => out.push(c),
        }
    }
    node.children = out;
    for c in node.children.iter_mut() {
        action_call_types(c);
    }
}

/// Записанная основная форма -> строки <BaseForm>: версия корня и тело на табуляцию глубже.
fn base_form_lines(data: &[u8]) -> Vec<String> {
    static EXT_INFO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\t<(?:AutoTime|UsePostingMode|RepostOnWrite|UseForFoldersAndItems|ReportFormType|AutoShowState|ReportResultViewMode)>").unwrap()
    });
    static VER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#" version="[^"]*""#).unwrap());
    static TAGLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\t+<").unwrap());
    let t = String::from_utf8_lossy(data);
    let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
    let ls: Vec<&str> = t.split("\r\n").collect();
    let at = ls.iter().position(|l| l.starts_with("<Form") && l[5..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_')).unwrap_or(0);
    let version = VER.find(ls[at]).map_or("", |m| m.as_str());
    let end = ls.iter().rposition(|l| *l == "</Form>").unwrap_or(ls.len());
    let mut body: Vec<&str> = ls[at + 1..end].to_vec();
    if !body.iter().any(|l| l.starts_with("\t<ChildItems>")) {
        body.retain(|l| !EXT_INFO.is_match(l));
    }
    let mut out = vec![format!("\t<BaseForm{version}>")];
    out.extend(body.iter().map(|l| if TAGLINE.is_match(l) { format!("\t{l}") } else { l.to_string() }));
    out.push("\t</BaseForm>".into());
    out
}

fn root_attrs_in(attrs: &Value, format: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = attrs
        .as_array()
        .map(|v| v.iter().map(|q| (q[0].as_str().unwrap_or("").into(), q[1].as_str().unwrap_or("").into())).collect())
        .unwrap_or_default();
    if format < "2.21" {
        return out;
    }
    for (k, v) in out.iter_mut() {
        if k == "version" {
            *v = format.into();
        }
    }
    if !out.iter().any(|(k, _)| k == "xmlns:pal") {
        let i = out.iter().position(|(k, _)| k == "xmlns:lf").map_or(0, |i| i + 1);
        out.insert(i, a("xmlns:pal", "http://v8.1c.ru/8.1/data/ui/colors/palette"));
    }
    out
}

pub(crate) fn config_mode(src: &Path) -> (Option<String>, Option<String>) {
    static C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<compatibilityMode>(\d+\.\d+\.\d+)<").unwrap());
    static E: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<configurationExtensionCompatibilityMode>(\d+\.\d+\.\d+)<").unwrap());
    let t = std::fs::read_to_string(src.join("Configuration").join("Configuration.mdo")).unwrap_or_default();
    (C.captures(&t).map(|c| c[1].to_string()), E.captures(&t).map(|c| c[1].to_string()))
}

fn root_attrs_of(rev: &Value, src: &Path) -> Value {
    let (c, e) = config_mode(src);
    let m = c.or(e);
    let by = rev["rootAttrsBy"].as_object();
    match (m, by) {
        (Some(m), Some(by)) if !by.is_empty() => {
            let mn = compat_num(&m);
            let mut keys: Vec<&String> = by.keys().collect();
            keys.sort_by_key(|k| ((compat_num(k) - mn).abs(), compat_num(k)));
            by[keys[0].as_str()].clone()
        }
        _ => rev["rootAttrs"].clone(),
    }
}

pub(crate) fn is_external_form(rel: &str) -> bool {
    rel.starts_with("ExternalDataProcessors/") || rel.starts_with("ExternalReports/")
}

/// Вход конвертера: путь Form.form от src -> [(путь выгрузки, байты)].
pub fn form_to_xml(src: &Path, rel: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let extension = is_extension_project(src);
    let s = schema(extension, is_external_form(rel));
    let base_rel = format!("{}BaseForm/Form.form", rel.strip_suffix("Form.form").unwrap_or(rel));
    let base = if crate::common::fs::rel_path(src, &base_rel).exists() {
        Some(base_form_lines(&form_to_xml(src, &base_rel)?[0].1))
    } else {
        None
    };
    // an extension without a mode of its own is in its extension compatibility mode (ST-33: in 8.3.16 EDT exports
    // no AllowGettingCurrentRowURL of a table), as form_xml_to_edt_of_project reads it
    let (own, compat) = {
        let (c, e) = config_mode(src);
        let own = c.as_deref().map_or(8003027, compat_num);
        (own, c.or(if extension { e } else { None }).map_or(8003027, |c| compat_num(&c)))
    };
    let format = format_of_project(src, compat);
    let conv = Conv {
        s,
        project_mode: format_num(&format) * 100_000_000 + compat,
        usual_as_auto: format_num(&format_of_project(src, own)) * 100_000_000 + own == USUAL_AS_AUTO_MODE,
        v85: format.as_str() >= "2.21",
        inject_cache: RefCell::new(HashMap::new()),
    };
    let dir = crate::common::fs::rel_path(src, rel).parent().map(Path::to_path_buf).unwrap_or_default();
    let text = String::from_utf8_lossy(&std::fs::read(crate::common::fs::rel_path(src, rel))?).into_owned();
    let mut edt = parse(&text)?;
    if format.as_str() >= "2.21" {
        unfold85(&mut edt);
    } else {
        drop_auto_command_bar(&mut edt);
    }
    // Опущенный RepostOnWrite формы документа прямой конвертер читает как true: false из EDT записывается.
    let ext_is_doc = |e: &Element| e.kid("extInfo").is_some_and(|k| k.attr("type") == Some("form:DocumentFormExtInfo"));
    if ext_is_doc(&edt) && (!extension || rel.starts_with("Documents/")) {
        let fext = edt.children.iter_mut().find(|c| c.local == "extInfo").unwrap();
        if fext.kid("repostOnWrite").is_none() {
            let nsmap = fext.nsmap.clone();
            fext.children.push(Element { nsmap, ..feature("repostOnWrite", "false") });
        }
    }
    if extension && !rel.starts_with("Documents/") {
        if let Some(i) = edt.children.iter().position(|c| {
            c.local == "extInfo"
                && c.attr("type") == Some("form:DocumentFormExtInfo")
                && c.children.iter().all(|x| x.local == "repostOnWrite")
        }) {
            edt.children.remove(i);
            warn("guess", "form-rev-bare-document-kind", &format!("{rel}: вид формы документа без обработчиков вне Documents не записан"));
        }
    }
    extension_actions(&mut edt);
    let mut ctx = Ctx { depth: 0, dir: dir.clone(), attr_name: String::new(), extension };
    let mut root = conv.body("Form", "Form", &edt, None, &mut ctx, false);
    action_call_types(&mut root);
    gantt_table_paths(&mut root);
    let mut ra = root_attrs_in(&root_attrs_of(&s.rev, src), &format);
    ra.extend(root.attrs.drain(..).filter(|(k, _)| k != "name" && k != "id"));
    root.attrs = ra;
    fix_pictures(&mut root, src, &dir, "");
    {
        let mut lists = Vec::new();
        for at in edt.kids_named("attributes") {
            if let Some(x) = at.kid("extInfo").filter(|x| x.attr("type") == Some("form:DynamicListExtInfo")) {
                lists.push(super::form_paths::ListInfo {
                    name: kt(at, "name").unwrap_or("").into(),
                    query: kt(x, "queryText").map(String::from),
                    main_table: kt(x, "mainTable").map(String::from),
                    custom: kt(x, "customQuery") == Some("true"),
                    fields: x.kids_named("fields").filter_map(|f| f.kid("dataPath")).map(|d| d.text.clone()).filter(|t| !t.is_empty()).collect(),
                    calculated: x
                        .kids_named("calculatedFields")
                        .filter_map(|f| f.kid("dataPath"))
                        .map(|d| d.text.clone())
                        .filter(|t| !t.is_empty())
                        .collect(),
                });
            }
        }
        if !lists.is_empty() {
            let marker = PathMarker::new(src, &lists);
            mark_paths(&mut root, &marker);
        }
    }
    fix_dynamic_names(&mut root, 1);
    // A Russian configuration names its forms' bars ФормаКоманднаяПанель; one without a name (name="" in the dump)
    // is FormCommandBar in EDT, which needs a name (29 of 3 587 forms of УТ 11, 1 of 97 of the demo)
    let unnamed_bar = !(base.is_some() || rel.ends_with("/BaseForm/Form.form")) && super::object::script_russian();
    if unnamed_bar {
        if let Some(bar) = root.children.iter_mut().find(|c| c.name == "AutoCommandBar") {
            if let Some(at) = bar.attrs.iter().position(|(k, v)| k == "name" && v == "FormCommandBar") {
                bar.attrs[at].1 = String::new();
            }
        }
    }
    if base.is_some() || rel.ends_with("/BaseForm/Form.form") {
        if let Some(bar) = root.children.iter_mut().find(|c| c.name == "AutoCommandBar") {
            if let Some(at) = bar.attrs.iter().position(|(k, v)| k == "name" && v == "FormCommandBar") {
                bar.attrs[at].1 = String::new();
                warn("guess", "form-rev-borrowed-bar-name", &format!("{rel}: FormCommandBar заимствованной формы записан без имени, как в выгрузках"));
            }
        }
    }
    show_command_bar_85(&mut root);
    let mut lines = vec!["<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    write(&root, "", &mut lines);
    if let Some(base) = base {
        let at = lines.len() - 1;
        lines.splice(at..at, base);
    }
    let mut data = BOM.to_vec();
    data.extend_from_slice(lines.join("\r\n").as_bytes());
    let out = format!("{}/Ext/Form.xml", rel.strip_suffix("/Form.form").unwrap_or(rel));
    Ok(vec![(out, data)])
}

/// 8.5 (формат 2.21 и новее): у формы без командной панели (`CommandBarLocation` None) выгрузка пишет и
/// `<ShowCommandBar>false</ShowCommandBar>`; EDT это значение по умолчанию не хранит.
fn show_command_bar_85(root: &mut F) {
    let v85 = root.attrs.iter().any(|(k, v)| k == "version" && v.as_str() >= "2.21");
    if !v85 || root.children.iter().any(|c| c.name == "ShowCommandBar") {
        return;
    }
    if let Some(at) = root.children.iter().position(|c| c.name == "CommandBarLocation" && c.text.as_deref() == Some("None")) {
        root.children.insert(at + 1, F { name: "ShowCommandBar".into(), attrs: vec![], children: vec![], text: Some("false".into()), raw: None, dq: None });
    }
}

// ---- пути динамических списков ----

const PATH_TAGS: &[&str] = &["DataPath", "Field", "RowPictureDataPath", "FooterDataPath"];

fn item_paths(root: &F) -> HashMap<String, String> {
    fn walk(n: &F, out: &mut HashMap<String, String>) {
        if n.name == "Table" {
            let name = n.attrs.iter().find(|(k, _)| k == "name").map(|x| x.1.clone());
            let dp = n.children.iter().find(|c| c.name == "DataPath").and_then(|c| c.text.clone());
            if let (Some(name), Some(dp)) = (name, dp) {
                if !name.is_empty() && !dp.is_empty() && !dp.contains('.') {
                    out.insert(name, dp.trim_start_matches('~').to_string());
                }
            }
        }
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut out = HashMap::new();
    walk(root, &mut out);
    out
}

fn mark_paths(root: &mut F, mark: &PathMarker) {
    let items = item_paths(root);
    fn walk(node: &mut F, mark: &PathMarker, items: &HashMap<String, String>) {
        static CUR: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"^~?(?:Items|Элементы)\.([^.~]+)\.(?:CurrentData|ТекущиеДанные)\.([^~.]+)$").unwrap()
        });
        let leaf = node.text.is_some() && node.children.is_empty();
        let text = node.text.clone().unwrap_or_default();
        let cur = if leaf { CUR.captures(&text) } else { None };
        let mut handled = false;
        if let Some(c) = &cur {
            if let Some(list) = items.get(&c[1]) {
                if !mark.tabular(list, &c[2]) && (PATH_TAGS.contains(&node.name.as_str()) || node.name == "Attribute") {
                    let plain = text.trim_start_matches('~').to_string();
                    node.text = Some(if mark.mark(&format!("{list}.{}", &c[2])).starts_with('~') { format!("~{plain}") } else { plain });
                    handled = true;
                }
            }
        }
        if !handled && PATH_TAGS.contains(&node.name.as_str()) && leaf {
            node.text = Some(mark.mark(&text));
        }
        for c in node.children.iter_mut() {
            walk(c, mark, items);
        }
    }
    walk(root, mark, &items);
}

