//! Port of tools/edt-xml/mdo.mjs (+ mdo-ext.mjs, ui-values.mjs, order-borrow.mjs):
//! Configurator object descriptor (X.xml + folded parts) -> EDT .mdo.
use crate::common::fs::read_file;
use crate::common::shape::{
    feature_of, lc, record_props, shape_of, value_key, value_map, Prop, Shape,
};
use crate::common::warn::warn;
use crate::tree::parse::{self, Element};
use crate::tree::write::{a, ch, el, empty, serialize_edt, tx, N};
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

// ---------------------------------------------------------------- schema

static SCHEMA: LazyLock<Value> = LazyLock::new(|| {
    let gz: &[u8] = include_bytes!("../../data/schema-mdo.json.gz");
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("mdo schema");
    serde_json::from_str(&s).expect("mdo schema json")
});

thread_local! {
    /// Blocks the converter sets at run time (mdo.mjs mutates the schema for an own enum value).
    static OWN_EXT: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
    static SIBLINGS: RefCell<HashMap<String, Vec<Vec<String>>>> = RefCell::new(HashMap::new());
    static SPELLINGS: RefCell<Option<HashMap<String, String>>> = const { RefCell::new(None) };
}

fn schema() -> &'static Map<String, Value> {
    SCHEMA.as_object().expect("schema object")
}
pub fn schema_get(k: &str) -> Option<&'static Value> {
    schema().get(k)
}
fn ctx(k: &str) -> Option<&'static Value> {
    schema().get(k)
}
fn ctx_get(k: &str, f: &str) -> Option<&'static Value> {
    ctx(k).and_then(|c| c.get(f))
}
fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}
fn list_has(v: Option<&Value>, s: &str) -> bool {
    v.and_then(|v| v.as_array())
        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(s)))
}
fn edt_order(k: &str) -> Vec<String> {
    str_list(ctx_get(k, "edtOrder"))
}
fn met_has(met: Option<&Value>, a: &str, b: &str) -> bool {
    list_has(met.and_then(|m| m.get(a)), b)
}
fn num(v: Option<&Value>) -> f64 {
    v.and_then(|v| v.as_f64()).unwrap_or(0.0)
}
/// JS `String(value)` of a JSON default.
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        _ => v.to_string(),
    }
}
fn ext_block(k: &str, which: &str) -> Option<Value> {
    if which == "ownExt" {
        if let Some(v) = OWN_EXT.with(|o| o.borrow().get(k).cloned()) {
            return Some(v);
        }
    }
    ctx_get(k, which).filter(|v| !v.is_null()).cloned()
}

// ---------------------------------------------------------------- types and values

const NS_XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";
const NS_CORE: &str = "http://g5.1c.ru/v8/dt/mcore";
const NS_MDCLASS: &str = "http://g5.1c.ru/v8/dt/metadata/mdclass";
pub const EXT_NS: &str = "http://g5.1c.ru/v8/dt/metadata/mdclass/extension";

fn typed(t: &str) -> Option<&'static str> {
    Some(match t {
        "xr:DesignTimeRef" => "core:ReferenceValue",
        "xs:string" => "core:StringValue",
        "xs:boolean" => "core:BooleanValue",
        "xs:decimal" => "core:NumberValue",
        "xs:dateTime" => "core:DateValue",
        _ => return None,
    })
}
fn primitive(t: &str) -> Option<&'static str> {
    Some(match t {
        "xs:string" => "String",
        "xs:decimal" => "Number",
        "xs:boolean" => "Boolean",
        "xs:dateTime" => "Date",
        "xs:base64Binary" => "BinaryData",
        _ => return None,
    })
}
fn qualified_alias(t: &str) -> Option<&'static str> {
    Some(match t {
        "v8:ValueListType" => "ValueList",
        "dcsset:SettingsComposer" => "DataCompositionSettingsComposer",
        "dcscor:InputParameters" => "DataCompositionEditParameters",
        _ => return None,
    })
}
fn ns_prefix(ns: &str) -> Option<&'static str> {
    Some(match ns {
        "http://v8.1c.ru/8.1/data-composition-system/settings" => "dcsset",
        "http://v8.1c.ru/8.1/data-composition-system/core" => "dcscor",
        "http://v8.1c.ru/8.1/data-composition-system/schema" => "dcssch",
        _ => return None,
    })
}

static GEN_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(d\d+p\d+):(.+)$").unwrap());
static DCS_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^dcs(set|cor|sch):").unwrap());
static EXTERNAL_OBJECT_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^External(DataProcessor|Report)Object\.(.+)$").unwrap());
static VALUE_PROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^v|V)alue$").unwrap());
static XDTO_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^XDTO\w*Type$").unwrap());
static FORM_FEATURE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(default|auxiliary)\w*Form$").unwrap());
static DEFAULT_FORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Default\w*Form$").unwrap());
static FORM_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\w+\.[^.]+\.Form\.([^.]+)$").unwrap());
static CFG_CI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Main(Section)?)?CommandInterface$").unwrap());

fn canonical_prefix(c: &Element) -> String {
    if let Some(m) = GEN_PREFIX.captures(&c.text) {
        if let Some(p) = c.nsmap.get(&m[1]).and_then(|ns| ns_prefix(ns)) {
            return format!("{p}:{}", &m[2]);
        }
    }
    c.text.clone()
}

fn type_name(text: &str) -> String {
    if let Some(p) = primitive(text) {
        return p.into();
    }
    if let Some(q) = qualified_alias(text) {
        return q.into();
    }
    let name = match text.find(':') {
        Some(i) => &text[i + 1..],
        None => text,
    };
    if DCS_PREFIX.is_match(text) && !name.starts_with("DataComposition") {
        return format!("DataComposition{name}");
    }
    if let Some(m) = EXTERNAL_OBJECT_TYPE.captures(name) {
        return format!("External{}.{}", &m[1], &m[2]);
    }
    match name {
        "AnyIBRef" => "AnyRef".into(),
        "FlowchartContextType" => "GraphicalSchema".into(),
        _ => name.into(),
    }
}

fn qual_len(c: &Element, out: &mut Vec<N>) {
    if let Some(l) = c.kid_text("Length") {
        if !l.is_empty() && l != "0" {
            out.push(tx("length", l));
        }
    }
    if c.kid_text("AllowedLength") == Some("Fixed") {
        out.push(tx("fixed", "true"));
    }
}

/// <Type> with v8:Type / qualifiers -> EDT <type>.
pub fn convert_type(f: &str, x: &Element, type_id_as_types: bool) -> Vec<N> {
    let mut out = Vec::new();
    for c in &x.children {
        match c.local.as_str() {
            "Type" | "TypeSet" => out.push(tx("types", type_name(&canonical_prefix(c)))),
            "TypeId" => {
                if type_id_as_types {
                    out.push(tx("types", c.text.clone()));
                } else {
                    warn(
                        "loss",
                        "mdo-type-id",
                        &format!("{f} type id {}: EDT keeps an empty type", c.text),
                    );
                }
            }
            "StringQualifiers" | "BinaryDataQualifiers" => {
                let mut q = Vec::new();
                qual_len(c, &mut q);
                out.push(ch(
                    if c.local == "StringQualifiers" {
                        "stringQualifiers"
                    } else {
                        "binaryDataQualifiers"
                    },
                    q,
                ));
            }
            "NumberQualifiers" => {
                let mut q = Vec::new();
                if let Some(d) = c.kid_text("Digits") {
                    if !d.is_empty() && d != "0" {
                        q.push(tx("precision", d));
                    }
                }
                if let Some(s) = c.kid_text("FractionDigits") {
                    if !s.is_empty() && s != "0" {
                        q.push(tx("scale", s));
                    }
                }
                if c.kid_text("AllowedSign") == Some("Nonnegative") {
                    q.push(tx("nonNegative", "true"));
                }
                out.push(ch("numberQualifiers", q));
            }
            "DateQualifiers" => {
                let mut q = Vec::new();
                if let Some(fr) = c.kid_text("DateFractions") {
                    if !fr.is_empty() && fr != "DateTime" {
                        q.push(tx("dateFractions", fr));
                    }
                }
                out.push(ch("dateQualifiers", q));
            }
            _ => {}
        }
    }
    vec![ch(f, out)]
}

#[derive(Default)]
pub struct State {
    pub xsi: bool,
    pub form: bool,
    pub ext: bool,
    pub aggregates: bool,
    pub root: Option<PathBuf>,
    pub obj_rel: String,
}

fn xsi(t: &str) -> Vec<(String, String)> {
    vec![a("xsi:type", t)]
}

// ui-values.mjs
fn color_ref(text: &str) -> String {
    static BY_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+:[0-9a-f-]{36}$").unwrap());
    let Some(i) = text.find(':') else {
        return text.into();
    };
    if BY_ID.is_match(text) {
        return text.into();
    }
    let p = &text[..i];
    let pre = match p {
        "web" => "Web",
        "style" => "Style",
        "win" => "Windows",
        "sys" => "System",
        "pal" => "Palette",
        _ => p,
    };
    format!("{pre}.{}", &text[i + 1..])
}
pub fn color_def(text: &str) -> N {
    static HEX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^#([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})$").unwrap()
    });
    static PAL_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^#@\d+:[0-9a-f-]{36}$").unwrap());
    if let Some(m) = HEX.captures(text) {
        let chs = [("red", &m[1]), ("green", &m[2]), ("blue", &m[3])]
            .iter()
            .map(|(n, h)| (*n, u32::from_str_radix(h, 16).unwrap()))
            .filter(|(_, v)| *v != 0)
            .map(|(n, v)| tx(n, v.to_string()))
            .collect();
        return el("value", xsi("core:ColorDef"), chs, None);
    }
    if text == "auto" {
        warn(
            "loss",
            "edt-auto-color",
            "EDT keeps an automatic color as #000000",
        );
        return el("value", xsi("core:ColorDef"), vec![], None);
    }
    if PAL_ID.is_match(text) {
        warn(
            "loss",
            "edt-palette-color-id",
            &format!("EDT drops the palette color {text}"),
        );
        return el("value", xsi("core:ColorRef"), vec![tx("color", "")], None);
    }
    el(
        "value",
        xsi("core:ColorRef"),
        vec![tx("color", color_ref(text))],
        None,
    )
}
pub fn font_def_pub(x: &Element) -> N {
    font_def(x)
}
pub fn border_def_pub(x: &Element) -> N {
    border_def(x)
}
fn font_def(x: &Element) -> N {
    let r = x.attr("ref");
    let mut k = Vec::new();
    if let Some(r) = r {
        k.push(tx("font", color_ref(r)));
    }
    if let Some(f) = x.attr("faceName") {
        if !f.is_empty() {
            k.push(tx("faceName", f));
        }
    }
    if let Some(h) = x.attr("height") {
        if r.is_some() || h != "0" {
            k.push(tx(
                "height",
                if h.contains('.') {
                    h.to_string()
                } else {
                    format!("{h}.0")
                },
            ));
        }
    }
    for n in ["bold", "italic", "underline", "strikeout"] {
        if let Some(v) = x.attr(n) {
            if r.is_some() || v != "false" {
                k.push(tx(n, v));
            }
        }
    }
    if let Some(s) = x.attr("scale") {
        if r.is_some() || s != "100" {
            k.push(tx("scale", s));
        }
    }
    let kind = if r.is_some() {
        "core:FontRef"
    } else if x.attr("kind") == Some("AutoFont") {
        "core:AutoFont"
    } else {
        "core:FontDef"
    };
    el("value", xsi(kind), k, None)
}
fn border_def(x: &Element) -> N {
    let mut k = Vec::new();
    if let Some(s) = x
        .children
        .iter()
        .find(|c| c.local == "style")
        .map(|c| c.text.as_str())
    {
        if !s.is_empty() && s != "WithoutBorder" {
            k.push(tx("style", s));
        }
    }
    if let Some(w) = x.attr("width") {
        if w != "0" {
            k.push(tx("width", w));
        }
    }
    el("value", xsi("core:BorderDef"), k, None)
}
fn ui_value(f: &str, x: &Element) -> Option<N> {
    match x.attr("type") {
        Some("v8ui:Color") => Some(el(
            f,
            xsi("core:ColorValue"),
            vec![color_def(&x.text)],
            None,
        )),
        Some("v8ui:Font") => Some(el(f, xsi("core:FontValue"), vec![font_def(x)], None)),
        Some("v8ui:Border") => Some(el(f, xsi("core:BorderValue"), vec![border_def(x)], None)),
        _ => None,
    }
}

/// A value-typed XML element (xsi:type / nil) -> EDT core value object.
pub fn typed_value(f: &str, x: &Element, st: &mut State) -> Option<N> {
    if x.attr("nil") == Some("true") {
        st.xsi = true;
        return Some(el(f, xsi("core:UndefinedValue"), vec![], None));
    }
    let t = x.attr("type");
    if t == Some("v8:FixedArray") {
        st.xsi = true;
        let vals = x
            .children
            .iter()
            .map(|v| typed_value("values", v, st).unwrap_or_else(|| tx("values", v.text.clone())))
            .collect();
        return Some(el(f, xsi("core:FixedArrayValue"), vals, None));
    }
    if let Some(u) = ui_value(f, x) {
        st.xsi = true;
        return Some(u);
    }
    if t == Some("ent:AccountType") {
        st.xsi = true;
        st.form = true;
        return Some(el(
            f,
            xsi("form:AccountTypeValue"),
            if x.text == "Active" {
                vec![]
            } else {
                vec![tx("value", x.text.clone())]
            },
            None,
        ));
    }
    if t == Some("xr:ValueList") && x.children.is_empty() {
        st.xsi = true;
        return Some(el(f, xsi("core:ValueList"), vec![], None));
    }
    if t == Some("v8:StandardPeriod") {
        st.xsi = true;
        let c = x
            .children
            .iter()
            .filter(|c| !(c.local == "variant" && c.text == "Custom"))
            .map(|c| tx(c.local.clone(), c.text.clone()))
            .collect();
        return Some(el(
            f,
            xsi("core:StandardPeriodValue"),
            vec![ch("value", c)],
            None,
        ));
    }
    if t == Some("v8:TypeDescription") {
        st.xsi = true;
        return Some(el(
            f,
            xsi("core:TypeDescriptionValue"),
            convert_type("value", x, false),
            None,
        ));
    }
    if t == Some("ent:ComparisonType") {
        st.xsi = true;
        return Some(el(
            f,
            xsi("core:SysEnumValue"),
            vec![tx("value", format!("ComparisonType.{}", x.text))],
            None,
        ));
    }
    if let Some(t) = t {
        if DCS_PREFIX.is_match(t) && x.children.is_empty() {
            st.xsi = true;
            return Some(el(
                f,
                xsi("core:SysEnumValue"),
                vec![tx("value", format!("{}.{}", type_name(t), x.text))],
                None,
            ));
        }
    }
    let core = typed(t?)?;
    st.xsi = true;
    let inner = if x.text.is_empty() || x.text == "false" {
        vec![]
    } else {
        vec![tx("value", x.text.clone())]
    };
    Some(el(f, xsi(core), inner, None))
}

// ---------------------------------------------------------------- properties

fn sibling_default(ctx_key: &str, prop: &str) -> Option<String> {
    let i = ctx_key.find('.')?;
    let tail = &ctx_key[i..];
    let mut ds: HashSet<String> = HashSet::new();
    let mut first = None;
    let mut n = 0;
    for (k, s) in schema() {
        if k == ctx_key || !k.ends_with(tail) || k.find('.') != Some(k.len() - tail.len()) {
            continue;
        }
        if let Some(d) = s.get("defaults").and_then(|d| d.get(prop)) {
            let d = js_str(d);
            if ds.insert(d.clone()) && first.is_none() {
                first = Some(d);
            }
            n += 1;
        }
    }
    if ds.len() == 1 && n >= 2 {
        first
    } else {
        None
    }
}

fn convert_prop(ctx_key: &str, p: &Prop, st: &mut State) -> Vec<N> {
    if (ctx_key == "@Picture" && p.local == "LoadTransparent")
        || list_has(ctx_get(ctx_key, "never"), &p.local)
    {
        return vec![];
    }
    if ctx(ctx_key).is_none() && ctx_key != "Language" {
        warn("guess", "mdo-unseen-context", ctx_key);
    } else if ctx(ctx_key).is_some() && !p.attr && !list_has(ctx_get(ctx_key, "xmlOrder"), &p.local)
    {
        warn(
            "guess",
            "mdo-unseen-property",
            &format!("{ctx_key} {}", p.local),
        );
    }
    let f = feature_of(ctx_key, &p.local);
    if p.attr {
        return vec![tx(f, p.value.clone())];
    }
    let x = p.el.unwrap();
    let def = ctx_get(ctx_key, "defaults")
        .and_then(|d| d.get(&p.local))
        .map(js_str);
    let vk = value_key(x);
    if def.as_deref() == Some(vk.as_str()) {
        return vec![];
    }
    if def.is_none()
        && list_has(ctx_get(ctx_key, "xmlOrder"), &p.local)
        && sibling_default(ctx_key, &p.local).as_deref() == Some(vk.as_str())
    {
        warn(
            "guess",
            "mdo-default-from-siblings",
            &format!("{ctx_key} {}={vk}", p.local),
        );
        return vec![];
    }
    let xt = x.attr("type");
    if p.local == "Color" && !x.text.is_empty() && x.children.is_empty() && xt.is_none() {
        st.xsi = true;
        let v = color_def(&x.text);
        return vec![el(f, v.attrs, v.children, None)];
    }
    if xt == Some("xr:ValueList")
        && !x.children.is_empty()
        && x.children
            .iter()
            .all(|i| i.kid("Value").and_then(|v| v.attr("type")) == Some("v8:KeyAndValue"))
    {
        return x
            .children
            .iter()
            .map(|i| {
                let kv = i.kid("Value").unwrap();
                ch(
                    f.clone(),
                    vec![
                        tx("key", kv.kid_text("Key").unwrap_or("")),
                        tx("value", kv.kid_text("Value").unwrap_or("")),
                    ],
                )
            })
            .collect();
    }
    if XDTO_TYPE.is_match(&p.local) && !x.text.is_empty() {
        let (ns, local) = x.qname(&x.text);
        return vec![ch(f, vec![tx("name", local), tx("nsUri", ns)])];
    }
    if p.local == "XDTOPackages" {
        st.xsi = true;
        return x
            .children
            .iter()
            .map(|i| {
                let v = i.kid("Value");
                let t = if v.and_then(|v| v.attr("type")) == Some("xr:MDObjectRef") {
                    "core:ReferenceValue"
                } else {
                    "core:StringValue"
                };
                el(
                    f.clone(),
                    xsi(t),
                    vec![tx("value", v.map(|v| v.text.clone()).unwrap_or_default())],
                    None,
                )
            })
            .collect();
    }
    if VALUE_PROP.is_match(&p.local) && (xt.is_some() || x.attr("nil").is_some()) {
        if let Some(v) = typed_value(&f, x, st) {
            return vec![v];
        }
        warn(
            "guess",
            "mdo-unknown-value-type",
            &format!("{ctx_key} {} {}", p.local, xt.unwrap_or("undefined")),
        );
    }
    let mapv = |v: &str| {
        value_map(&p.local, v)
            .map(String::from)
            .unwrap_or_else(|| v.to_string())
    };
    match shape_of(x) {
        Shape::Nil => {
            st.xsi = true;
            vec![el(f, xsi("core:UndefinedValue"), vec![], None)]
        }
        Shape::Empty => {
            if p.local == "Type" {
                vec![empty(f)]
            } else if def.is_some() {
                vec![tx(f, "")]
            } else {
                vec![]
            }
        }
        Shape::Text => vec![tx(f, mapv(&x.text))],
        Shape::Local => x
            .children
            .iter()
            .map(|i| {
                ch(
                    f.clone(),
                    vec![
                        tx("key", i.kid_text("lang").unwrap_or("")),
                        tx("value", i.kid_text("content").unwrap_or("")),
                    ],
                )
            })
            .collect(),
        Shape::Type => convert_type(&f, x, false),
        Shape::List => {
            let items: Vec<&Element> = x
                .children
                .iter()
                .filter(|i| i.attr("nil") != Some("true"))
                .collect();
            if items.len() < x.children.len() {
                warn(
                    "loss",
                    "mdo-nil-list-item",
                    &format!("{ctx_key} {}: EDT drops nil items", p.local),
                );
            }
            items.iter().map(|i| tx(f.clone(), mapv(&i.text))).collect()
        }
        Shape::Records => x
            .children
            .iter()
            .map(|i| {
                record(
                    &format!("@{}", p.local),
                    &f,
                    Some(i),
                    st,
                    vec![],
                    None,
                    false,
                )
            })
            .collect(),
        Shape::Record => vec![record(
            &format!("@{}", p.local),
            &f,
            Some(x),
            st,
            vec![],
            None,
            false,
        )],
    }
}

// ---------------------------------------------------------------- ordering

fn sibling_orders(ctx_key: &str) -> Vec<Vec<String>> {
    if let Some(v) = SIBLINGS.with(|s| s.borrow().get(ctx_key).cloned()) {
        return v;
    }
    let kind = |k: &str| k.find('.').map(|i| k[i..].to_string()).unwrap_or_default();
    let mine = kind(ctx_key);
    let v: Vec<Vec<String>> = schema()
        .iter()
        .filter(|(k, e)| {
            k.as_str() != ctx_key
                && kind(k) == mine
                && e.get("edtOrder").is_some_and(|o| !o.is_null())
        })
        .map(|(_, e)| str_list(e.get("edtOrder")))
        .collect();
    SIBLINGS.with(|s| s.borrow_mut().insert(ctx_key.into(), v.clone()));
    v
}

/// order-borrow.mjs
fn borrowed_rank(name: &str, rank: &HashMap<String, f64>, siblings: &[Vec<String>]) -> Option<f64> {
    let mut votes: Vec<(String, usize)> = Vec::new();
    for order in siblings {
        let Some(at) = order.iter().position(|n| n == name) else {
            continue;
        };
        let pred = (0..at)
            .rev()
            .find(|&i| rank.contains_key(&order[i]))
            .map(|i| order[i].clone())
            .unwrap_or_default();
        match votes.iter_mut().find(|(k, _)| *k == pred) {
            Some((_, n)) => *n += 1,
            None => votes.push((pred, 1)),
        }
    }
    if votes.is_empty() {
        return None;
    }
    votes.sort_by(|a, b| {
        b.1.cmp(&a.1).then_with(|| {
            if a.0.encode_utf16().lt(b.0.encode_utf16()) {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        })
    });
    let pred = &votes[0].0;
    Some(if pred.is_empty() {
        -0.5
    } else {
        rank[pred] + 0.5
    })
}

pub fn stable_sort(nodes: Vec<N>, ranks: &[f64]) -> Vec<N> {
    stable_sort_by_rank(nodes, ranks)
}
pub fn edt_order_of(k: &str) -> Vec<String> {
    edt_order(k)
}

fn stable_sort_by_rank(nodes: Vec<N>, ranks: &[f64]) -> Vec<N> {
    let mut idx: Vec<usize> = (0..nodes.len()).collect();
    idx.sort_by(|&a, &b| {
        let d = ranks[a] - ranks[b];
        if d != 0.0 && !d.is_nan() {
            d.partial_cmp(&0.0).unwrap()
        } else {
            a.cmp(&b)
        }
    });
    let mut slots: Vec<Option<N>> = nodes.into_iter().map(Some).collect();
    idx.into_iter().map(|i| slots[i].take().unwrap()).collect()
}

fn ordered(ctx_key: &str, nodes: Vec<N>, from_xml: usize) -> Vec<N> {
    let order = edt_order(ctx_key);
    let rank: HashMap<String, f64> = order
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i as f64))
        .collect();
    let mut prev = -1.0f64;
    let mut ranks = Vec::with_capacity(nodes.len());
    for (i, n) in nodes.iter().enumerate() {
        let r = if let Some(&r) = rank.get(&n.name) {
            prev = r;
            r
        } else if order.is_empty() {
            1e6
        } else if let Some(b) = borrowed_rank(&n.name, &rank, &sibling_orders(ctx_key)) {
            warn(
                "guess",
                "mdo-unseen-order",
                &format!(
                    "{ctx_key} {}: placed as in contexts of the same kind",
                    n.name
                ),
            );
            prev = b + i as f64 * 1e-6;
            prev
        } else if i < from_xml && prev >= 0.0 {
            warn(
                "guess",
                "mdo-unseen-order",
                &format!(
                    "{ctx_key} {}: placed after its predecessor in the dump",
                    n.name
                ),
            );
            prev += 1e-3;
            prev
        } else {
            1e6
        };
        ranks.push(r);
    }
    let out = stable_sort_by_rank(nodes, &ranks);
    if let Some(met) = ctx_get(ctx_key, "met").filter(|m| !m.is_null()) {
        let mut names: Vec<&str> = Vec::new();
        for n in &out {
            if rank.contains_key(&n.name) && !names.contains(&n.name.as_str()) {
                names.push(&n.name);
            }
        }
        for j in 1..names.len() {
            for i in 0..j {
                let (x, y) = (names[i], names[j]);
                if !met_has(Some(met), y, x) && !met_has(Some(met), x, y) {
                    warn(
                        "guess",
                        "mdo-order-unseen-pair",
                        &format!("{ctx_key}: {x} before {y} never seen together"),
                    );
                }
            }
        }
    }
    out
}

const BEFORE_EXTENSION: [&str; 4] = ["name", "objectBelonging", "producedTypes", "synonym"];
const INFO_TEXTS: [&str; 5] = [
    "BriefInformation",
    "DetailedInformation",
    "Copyright",
    "VendorInformationAddress",
    "ConfigurationInformationAddress",
];

fn after_extension(ctx_key: &str, out: Vec<N>) -> Vec<N> {
    let Some(at) = out.iter().position(|n| n.name == "extension") else {
        return out;
    };
    let met = ctx_get(ctx_key, "met");
    let moved: Vec<usize> = (0..at)
        .filter(|&i| {
            let n = &out[i].name;
            !BEFORE_EXTENSION.contains(&n.as_str())
                && !met_has(met, n, "extension")
                && !met_has(met, "extension", n)
        })
        .collect();
    if moved.is_empty() {
        return out;
    }
    let mut moved_nodes = Vec::new();
    let mut rest = Vec::new();
    let mut ext_pos = 0;
    for (i, n) in out.into_iter().enumerate() {
        if moved.contains(&i) {
            moved_nodes.push(n);
        } else {
            if i == at {
                ext_pos = rest.len();
            }
            rest.push(n);
        }
    }
    let tail = rest.split_off(ext_pos + 1);
    rest.extend(moved_nodes);
    rest.extend(tail);
    rest
}

// ---------------------------------------------------------------- borrowed objects (mdo-ext.mjs)

const EXT_SKIP: [&str; 3] = ["Name", "ObjectBelonging", "Comment"];
const TYPE_PROPS: [&str; 2] = ["Type", "CommandParameterType"];
fn adopted(props: &[Prop]) -> bool {
    props
        .iter()
        .any(|p| p.local == "ObjectBelonging" && p.el.is_some_and(|e| e.text == "Adopted"))
}
fn is_ext_type(p: &Prop) -> bool {
    p.el.is_some_and(|e| {
        TYPE_PROPS.contains(&p.local.as_str())
            && (matches!(shape_of(e), Shape::Type | Shape::Empty)
                || e.attr("type") == Some("xr:ExtendedProperty"))
    })
}
fn ext_feature(ctx_key: &str, p: &Prop) -> String {
    if is_ext_type(p) {
        format!("{}Extension", feature_of(ctx_key, &p.local))
    } else {
        feature_of(ctx_key, &p.local)
    }
}
fn property_states(info: Option<&Element>) -> Vec<(String, String)> {
    info.map(|i| {
        i.kids_named("PropertyState")
            .map(|s| {
                (
                    s.kid_text("Property").unwrap_or("").to_string(),
                    s.kid_text("State").unwrap_or("").to_string(),
                )
            })
            .collect()
    })
    .unwrap_or_default()
}
fn ext_state_key(p: &Prop) -> String {
    if p.el
        .is_some_and(|e| e.children.is_empty() && e.text.is_empty())
    {
        format!("{}=", p.local)
    } else {
        p.local.clone()
    }
}
fn base_object_id(props: &[Prop]) -> Option<String> {
    props
        .iter()
        .find(|p| p.local == "ExtendedConfigurationObject")
        .and_then(|p| p.el)
        .map(|e| e.text.clone())
}

fn type_extension(f: &str, x: &Element) -> N {
    let extended = x.attr("type") == Some("xr:ExtendedProperty");
    let blank = Element::default();
    let src = if extended {
        x.kid("ExtendValue").unwrap_or(&blank)
    } else {
        x
    };
    let mut t = convert_type(f, src, false).remove(0);
    t.children = t
        .children
        .into_iter()
        .map(|c| {
            if c.name != "types" {
                c
            } else {
                ch(
                    "types",
                    vec![
                        tx("state", if extended { "Extended" } else { "Checked" }),
                        tx("type", c.text.unwrap_or_default()),
                    ],
                )
            }
        })
        .collect();
    t
}

fn sibling_ext(ctx_key: &str, which: &str) -> Option<Value> {
    let kind = &ctx_key[ctx_key.rfind('.').map(|i| i + 1).unwrap_or(0)..];
    if kind == ctx_key {
        return None;
    }
    let depth = ctx_key.split('.').count();
    let mut cands: Vec<(&String, f64)> = schema()
        .iter()
        .filter(|(k, e)| {
            k.as_str() != ctx_key
                && k.ends_with(&format!(".{kind}"))
                && k.split('.').count() == depth
                && e.get(which)
                    .is_some_and(|b| !b.is_null() && b != &Value::Bool(false))
        })
        .map(|(k, e)| (k, num(e.get(which).and_then(|b| b.get("n")))))
        .collect();
    cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let best = cands.first().map(|c| c.0.clone());
    if let Some(b) = &best {
        warn(
            "guess",
            "mdo-ext-sibling-context",
            &format!("{ctx_key}: block as in {b}"),
        );
    }
    best.and_then(|b| ctx_get(&b, which).cloned())
}

fn block_spelling(f0: &str) -> String {
    SPELLINGS.with(|s| {
        let mut s = s.borrow_mut();
        let m = s.get_or_insert_with(|| {
            let mut m = HashMap::new();
            for e in schema().values() {
                for which in ["ext", "ownExt"] {
                    for n in str_list(e.get(which).and_then(|b| b.get("order"))) {
                        m.insert(n.to_lowercase(), n);
                    }
                }
            }
            m
        });
        m.get(&f0.to_lowercase())
            .cloned()
            .unwrap_or_else(|| f0.into())
    })
}

fn object_predecessor(order: &[String], name: &str, rank: &HashMap<String, f64>) -> Option<f64> {
    let i = order
        .iter()
        .position(|o| o == name || format!("{o}Extension") == name)?;
    let known = |j: usize| -> Option<String> {
        [order[j].clone(), format!("{}Extension", order[j])]
            .into_iter()
            .find(|n| rank.contains_key(n))
    };
    let mut before = None;
    let mut after = None;
    for j in (0..i).rev() {
        if let Some(k) = known(j) {
            before = Some(rank[&k]);
            break;
        }
    }
    for j in i + 1..order.len() {
        if let Some(k) = known(j) {
            after = Some(rank[&k]);
            break;
        }
    }
    if let (Some(b), Some(a)) = (before, after) {
        if b > a {
            return Some(a - 1.0);
        }
    }
    if before.is_some() {
        return before;
    }
    for j in i + 1..order.len() {
        if let Some(k) = known(j) {
            return Some(rank[&k] - 1.0);
        }
    }
    None
}

fn other_object_predecessor(ctx_key: &str, name: &str, rank: &HashMap<String, f64>) -> Option<f64> {
    let mut others: Vec<(&String, &Value)> = schema()
        .iter()
        .filter(|(k, e)| {
            k.as_str() != ctx_key && !k.contains('.') && list_has(e.get("edtOrder"), name)
        })
        .collect();
    others.sort_by(|a, b| num(b.1.get("n")).partial_cmp(&num(a.1.get("n"))).unwrap());
    for (_, e) in others {
        if let Some(r) = object_predecessor(&str_list(e.get("edtOrder")), name, rank) {
            return Some(r);
        }
    }
    None
}

fn form_predecessor(order: &[String], name: &str, rank: &HashMap<String, f64>) -> Option<f64> {
    if !FORM_FEATURE.is_match(name) {
        return None;
    }
    let i = order.iter().position(|o| o == name)?;
    for o in &order[i + 1..] {
        if FORM_FEATURE.is_match(o) {
            if let Some(r) = rank.get(o) {
                return Some(r - 1.0);
            }
        }
    }
    for j in (0..i).rev() {
        if FORM_FEATURE.is_match(&order[j]) {
            if let Some(r) = rank.get(&order[j]) {
                return Some(*r);
            }
        }
    }
    Some(rank.values().fold(0.0f64, |m, &v| m.max(v)))
}

fn block_predecessor(name: &str, rank: &HashMap<String, f64>) -> Option<f64> {
    for e in schema().values() {
        for which in ["ext", "ownExt"] {
            let o = str_list(e.get(which).and_then(|b| b.get("order")));
            if let Some(i) = o.iter().position(|n| n == name) {
                for j in (0..i).rev() {
                    if let Some(r) = rank.get(&o[j]) {
                        return Some(*r);
                    }
                }
            }
        }
    }
    for e in schema().values() {
        for which in ["ext", "ownExt"] {
            if str_list(e.get(which).and_then(|b| b.get("order")))
                .first()
                .map(String::as_str)
                == Some(name)
            {
                return Some(-1.0);
            }
        }
    }
    None
}

fn form_in_extension(st: &State, r: Option<&str>) -> bool {
    let (Some(root), Some(r)) = (&st.root, r) else {
        return false;
    };
    let Some(m) = FORM_REF.captures(r) else {
        return false;
    };
    crate::common::fs::rel_path(root, &format!("{}/Forms/{}.xml", st.obj_rel, &m[1])).exists()
}

fn learned_str(l: &Map<String, Value>, k: &str) -> Option<String> {
    l.get(k).map(js_str)
}

pub fn extension_node(
    ctx_key: &str,
    props: &[Prop],
    info: Option<&Element>,
    st: &mut State,
    which: &str,
    extra: &[N],
) -> N {
    let e = ext_block(ctx_key, which).or_else(|| sibling_ext(ctx_key, which));
    if e.is_none() {
        warn(
            "guess",
            "mdo-ext-unseen-context",
            &format!("{ctx_key}: properties written as Checked"),
        );
    }
    let empty_map = Map::new();
    let learned = e
        .as_ref()
        .and_then(|e| e.get("state"))
        .and_then(|s| s.as_object())
        .unwrap_or(&empty_map);
    let e_order = str_list(e.as_ref().and_then(|e| e.get("order")));
    let mut nodes: Vec<N> = Vec::new();
    let pstates = property_states(info);
    for p in props {
        if EXT_SKIP.contains(&p.local.as_str()) {
            continue;
        }
        let f0 = ext_feature(ctx_key, p);
        let f = e_order
            .iter()
            .find(|n| n.to_lowercase() == f0.to_lowercase())
            .cloned()
            .unwrap_or_else(|| block_spelling(&f0));
        if is_ext_type(p) && which == "ext" {
            nodes.push(type_extension(&f, p.el.unwrap()));
            continue;
        }
        let sk = ext_state_key(p);
        let lp = learned_str(learned, &p.local);
        let mut s = learned_str(learned, &sk).or_else(|| {
            if sk.ends_with('=')
                && e.is_some()
                && p.local != "Numerator"
                && (lp.as_deref() == Some("Extended") || lp.is_none())
            {
                Some("-".into())
            } else {
                lp.clone()
            }
        });
        if s.is_none() && p.local == "Synonym" {
            s = Some("Extended".into());
        }
        if s.is_none()
            && ctx_key == "Configuration"
            && (p.local == "Caption" || p.local == "ShortCaption")
        {
            s = Some("-".into());
        }
        if s.is_none() && ctx_key == "Configuration" && INFO_TEXTS.contains(&p.local.as_str()) {
            s = learned_str(learned, &format!("{}=", p.local));
        }
        if s.is_none()
            && which == "ownExt"
            && learned.contains_key(&format!("{}=", p.local))
            && ext_state_key(p) != format!("{}=", p.local)
        {
            s = Some(learned_str(learned, "Synonym").unwrap_or_else(|| "Extended".into()));
        }
        let mut s = match s {
            Some(s) => s,
            None => {
                let s = if which == "ownExt" { "-" } else { "Checked" };
                if e.is_some() {
                    warn(
                        "guess",
                        "mdo-ext-unseen-property",
                        &format!("{ctx_key} {}: {s}", p.local),
                    );
                }
                s.to_string()
            }
        };
        if s == "Checked"
            && DEFAULT_FORM.is_match(&p.local)
            && st.root.is_some()
            && form_in_extension(st, p.el.map(|e| e.text.as_str()))
        {
            s = "Extended".into();
        }
        if s == "Checked"
            && pstates
                .iter()
                .any(|(pr, x)| *pr == p.local && x == "Notify")
        {
            s = "Notify".into();
        }
        if s == "-" {
            continue;
        }
        if s == "<>" {
            warn(
                "guess",
                "mdo-ext-structured-state",
                &format!("{ctx_key} {}: left out", p.local),
            );
            continue;
        }
        nodes.push(tx(f, s));
    }
    for (property, xs) in &pstates {
        if TYPE_PROPS.contains(&property.as_str()) {
            continue;
        }
        let l = learned_str(learned, &format!("#{property}"));
        let tail = |l: &str| l[l.find("=>").map(|i| i + 2).unwrap_or(1).min(l.len())..].to_string();
        let mut s = match &l {
            Some(l) => tail(l),
            None => {
                if ctx_key == "Configuration" && property == "OrdinaryApplicationModule" {
                    "-".into()
                } else {
                    xs.clone()
                }
            }
        };
        if ctx_key == "Configuration"
            && CFG_CI.is_match(property)
            && st
                .root
                .as_ref()
                .is_some_and(|r| r.join("Ext").join(format!("{property}.xml")).exists())
        {
            s = xs.clone();
        }
        if l.is_none() {
            warn(
                "guess",
                "mdo-ext-unseen-property",
                &format!("{ctx_key} state of {property}: {xs}"),
            );
        }
        let lp = lc(property);
        if s == "-" || s == "<>" || nodes.iter().any(|n| n.name == lp) {
            continue;
        }
        nodes.push(tx(lp, s));
    }
    if extra.iter().any(|n| n.name == "predefined") && !nodes.iter().any(|n| n.name == "predefined")
    {
        nodes.push(tx("predefined", "Extended"));
    }
    let always = str_list(e.as_ref().and_then(|e| e.get("always")));
    for f in &always {
        if f.ends_with("Extension") && !nodes.iter().any(|n| &n.name == f) {
            nodes.push(empty(f.clone()));
        }
    }
    if ctx_key == "Role" {
        for f in &always {
            let mut c = f.chars();
            let cap = c
                .next()
                .map(|x| x.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default();
            let s = learned_str(learned, &format!("#{cap}"))
                .map(|l| l[l.find("=>").map(|i| i + 2).unwrap_or(1).min(l.len())..].to_string());
            if let Some(s) = s {
                if !s.is_empty() && s != "-" && s != "<>" && !nodes.iter().any(|n| &n.name == f) {
                    nodes.push(tx(f.clone(), s));
                }
            }
        }
    }
    let mut rank: HashMap<String, f64> = e_order
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i as f64))
        .collect();
    let own_order = edt_order(ctx_key);
    for n in &nodes {
        if e.is_none() || rank.contains_key(&n.name) {
            continue;
        }
        let cfg_at = if ctx_key == "Configuration" && rank.contains_key("commandInterface") {
            match n.name.as_str() {
                "homePageWorkArea" => Some(rank["commandInterface"] + 0.2 - 0.5),
                "mainSectionCommandInterface" => Some(rank["commandInterface"] + 0.4 - 0.5),
                _ => None,
            }
        } else {
            None
        };
        let at = cfg_at.or_else(|| {
            if n.name == "synonym" {
                Some(-2.5)
            } else {
                form_predecessor(&own_order, &n.name, &rank)
                    .or_else(|| object_predecessor(&own_order, &n.name, &rank))
                    .or_else(|| other_object_predecessor(ctx_key, &n.name, &rank))
                    .or_else(|| block_predecessor(&n.name, &rank))
            }
        });
        if let Some(at) = at {
            rank.insert(n.name.clone(), at + 0.5);
        }
        warn(
            "guess",
            "mdo-ext-unseen-order",
            &format!(
                "{ctx_key} {}: {}",
                n.name,
                if at.is_some() {
                    "placed as in another block"
                } else {
                    "placed last"
                }
            ),
        );
    }
    let ranks: Vec<f64> = nodes
        .iter()
        .map(|n| *rank.get(&n.name).unwrap_or(&1e6))
        .collect();
    let sorted = stable_sort_by_rank(nodes, &ranks);
    st.xsi = true;
    st.ext = true;
    let kind = &ctx_key[ctx_key.rfind('.').map(|i| i + 1).unwrap_or(0)..];
    let t = e
        .as_ref()
        .and_then(|e| e.get("type"))
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .map(String::from)
        .unwrap_or_else(|| format!("mdclassExtension:{kind}Extension"));
    el("extension", vec![a("xsi:type", t)], sorted, None)
}

// ---------------------------------------------------------------- records

fn record(
    ctx_key: &str,
    f: &str,
    x: Option<&Element>,
    st: &mut State,
    extra: Vec<N>,
    info: Option<&Element>,
    in_adopted: bool,
) -> N {
    let blank = Element::default();
    let x = x.unwrap_or(&blank);
    let props = record_props(x);
    let mut attrs = if ctx_key == "@Picture" {
        xsi("core:PictureRef")
    } else {
        vec![]
    };
    if !attrs.is_empty() {
        st.xsi = true;
    }
    if adopted(&props) {
        let dropped = str_list(ctx_get(ctx_key, "ext").and_then(|e| e.get("dropped")));
        let nodes: Vec<N> = props
            .iter()
            .filter(|p| {
                !is_ext_type(p)
                    && p.local != "ExtendedConfigurationObject"
                    && !dropped.contains(&p.local)
            })
            .flat_map(|p| convert_prop(ctx_key, p, st))
            .collect();
        if let Some(id) = base_object_id(&props) {
            attrs.push(a("extendedConfigurationObject", id));
        }
        let n = nodes.len();
        let blk = extension_node(ctx_key, &props, info, st, "ext", &extra);
        let mut all = nodes;
        all.push(blk);
        all.extend(extra);
        return el(
            f,
            attrs,
            after_extension(ctx_key, ordered(ctx_key, all, n)),
            None,
        );
    }
    let nodes: Vec<N> = props
        .iter()
        .flat_map(|p| convert_prop(ctx_key, p, st))
        .collect();
    if in_adopted
        && ctx(ctx_key).is_some()
        && ext_block(ctx_key, "ownExt").is_none()
        && ctx_key.ends_with(".EnumValue")
    {
        let v = serde_json::json!({ "n": 0, "type": "mdclassExtension:MdObjectExtension", "order": ["synonym"], "state": { "Synonym": "Extended" } });
        OWN_EXT.with(|o| o.borrow_mut().insert(ctx_key.into(), v));
        warn(
            "guess",
            "mdo-ext-own-enum-value",
            &format!("{ctx_key}: own value block as a tabular section's"),
        );
    }
    let own_block = if in_adopted && ctx(ctx_key).is_some() {
        ext_block(ctx_key, "ownExt").or_else(|| sibling_ext(ctx_key, "ownExt"))
    } else {
        None
    };
    let own = own_block
        .filter(|b| {
            b.get("type")
                .and_then(|t| t.as_str())
                .is_some_and(|t| !t.is_empty() && t != "-")
        })
        .map(|_| extension_node(ctx_key, &props, info, st, "ownExt", &[]));
    let n = nodes.len();
    let mut all = nodes;
    if let Some(o) = own {
        if !o.children.is_empty() {
            all.push(o);
        }
    }
    all.extend(extra);
    el(
        f,
        attrs,
        after_extension(ctx_key, ordered(ctx_key, all, n)),
        None,
    )
}

// ---------------------------------------------------------------- parts of an object

fn category_name(cat: &str) -> String {
    match cat {
        "TabularSection" => "objectType".into(),
        "TabularSectionRow" => "rowType".into(),
        "RoutePointRef" => "routePointRef".into(),
        "ExtDimensionTypes" => "extDimensionTypes".into(),
        "ExtDimensionTypesRow" => "extDimensionTypesRow".into(),
        "Characteristic" | "DefinedType" => "containerType".into(),
        _ => format!("{}Type", lc(cat)),
    }
}
const CATEGORY_ORDER: [&str; 26] = [
    "Object",
    "Ref",
    "Selection",
    "List",
    "Manager",
    "RecordSet",
    "RecordKey",
    "Record",
    "RecordManager",
    "ExtDimensions",
    "Recalcs",
    "RoutePointRef",
    "ExtDimensionTypes",
    "ExtDimensionTypesRow",
    "DisplacingCalculationTypes",
    "DisplacingCalculationTypesRow",
    "BaseCalculationTypes",
    "BaseCalculationTypesRow",
    "LeadingCalculationTypes",
    "LeadingCalculationTypesRow",
    "Characteristic",
    "ValueManager",
    "ValueKey",
    "TabularSection",
    "TabularSectionRow",
    "DefinedType",
];

fn produced_types(cls: &Element) -> Vec<N> {
    let Some(info) = cls.kid("InternalInfo") else {
        return vec![];
    };
    let order: &[&str] = match cls.local.as_str() {
        "Sequence" | "Recalculation" => &["Record", "Manager", "RecordSet"],
        "Table" => &[
            "Ref",
            "List",
            "Object",
            "Manager",
            "RecordManager",
            "RecordSet",
            "Record",
            "RecordKey",
        ],
        _ => &CATEGORY_ORDER,
    };
    let rank = |c: &str| order.iter().position(|o| *o == c).unwrap_or(1000);
    let mut gs: Vec<(&Element, String)> = info
        .kids_named("GeneratedType")
        .map(|g| (g, g.attr("category").unwrap_or("undefined").to_string()))
        .collect();
    gs.sort_by_key(|(_, c)| rank(c));
    let types: Vec<N> = gs
        .into_iter()
        .map(|(g, cat)| {
            el(
                category_name(&cat),
                vec![
                    a("typeId", g.kid_text("TypeId").unwrap_or("")),
                    a("valueTypeId", g.kid_text("ValueId").unwrap_or("")),
                ],
                vec![],
                None,
            )
        })
        .collect();
    if types.is_empty() {
        vec![]
    } else {
        vec![ch("producedTypes", types)]
    }
}

fn contained_objects(cls: &Element) -> Vec<N> {
    cls.kid("InternalInfo")
        .map(|i| {
            i.kids_named("ContainedObject")
                .map(|c| {
                    el(
                        "containedObjects",
                        vec![
                            a("classId", c.kid_text("ClassId").unwrap_or("")),
                            a("objectId", c.kid_text("ObjectId").unwrap_or("")),
                        ],
                        vec![],
                        None,
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_rel(root: &Path, rel: &str) -> Result<Element> {
    parse::parse(&String::from_utf8_lossy(&read_file(root, rel)?))
}

pub fn help_node(root: &Path, rel: Option<&str>) -> Result<Vec<N>> {
    let Some(rel) = rel else { return Ok(vec![]) };
    let h = parse_rel(root, rel)?;
    let pages: Vec<N> = h
        .kids_named("Page")
        .map(|p| ch("pages", vec![tx("lang", p.text.clone())]))
        .collect();
    Ok(if pages.is_empty() {
        vec![]
    } else {
        vec![ch("help", pages)]
    })
}

fn source_part(l: &str) -> Option<&'static str> {
    match l {
        "Table" => Some("tables"),
        "Cube" => Some("cubes"),
        "Function" => Some("functions"),
        _ => None,
    }
}
fn name_of(obj_rel: &str) -> &str {
    &obj_rel[obj_rel.rfind('/').map(|i| i + 1).unwrap_or(0)..]
}
fn uuid_first(mut n: N, uuid: Option<&str>) -> N {
    n.attrs.insert(0, a("uuid", uuid.unwrap_or("undefined")));
    n
}

#[allow(clippy::too_many_arguments)]
fn child_objects(
    ctx_key: &str,
    cls: &Element,
    obj_rel: &str,
    root: &Path,
    parts: &[String],
    st: &mut State,
    in_adopted: bool,
) -> Result<Vec<N>> {
    let Some(co) = cls.kid("ChildObjects") else {
        return Ok(vec![]);
    };
    let blank = Element::default();
    let here = in_adopted || adopted(&record_props(cls.kid("Properties").unwrap_or(&blank)));
    let part_set: HashSet<&str> = parts.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for x in &co.children {
        let f = format!("{}s", lc(&x.local));
        if x.local == "Form" || x.local == "Template" {
            let desc = format!("{obj_rel}/{}s/{}.xml", x.local, x.text);
            if !part_set.contains(desc.as_str()) {
                continue;
            }
            let d = parse_rel(root, &desc)?;
            let dc = d
                .children
                .iter()
                .find(|k| k.attr("uuid").is_some())
                .or(d.children.first())
                .unwrap_or(&blank);
            let help = format!("{obj_rel}/{}s/{}/Ext/Help.xml", x.local, x.text);
            let extra = if part_set.contains(help.as_str()) {
                help_node(root, Some(&help))?
            } else {
                vec![]
            };
            let node = record(
                &format!("{ctx_key}.{}", x.local),
                &f,
                dc.kid("Properties"),
                st,
                extra,
                dc.kid("InternalInfo"),
                here,
            );
            out.push(uuid_first(node, dc.attr("uuid")));
            continue;
        }
        if x.local == "Recalculation" && x.attr("uuid").is_none() {
            let desc = format!("{obj_rel}/Recalculations/{}.xml", x.text);
            if !part_set.contains(desc.as_str()) {
                continue;
            }
            let d = parse_rel(root, &desc)?;
            let dc = d
                .children
                .iter()
                .find(|k| k.attr("uuid").is_some())
                .or(d.children.first())
                .unwrap_or(&blank);
            let k = format!("{ctx_key}.Recalculation");
            let nested = child_objects(&k, dc, obj_rel, root, parts, st, here)?;
            let mut extra = produced_types(dc);
            extra.extend(nested);
            let node = record(
                &k,
                "recalculations",
                dc.kid("Properties"),
                st,
                extra,
                None,
                false,
            );
            out.push(uuid_first(node, dc.attr("uuid")));
            continue;
        }
        if x.local == "Subsystem" && x.attr("uuid").is_none() {
            out.push(tx("subsystems", x.text.clone()));
            continue;
        }
        if cls.local == "ExternalDataSource" && x.attr("uuid").is_none() {
            if let Some(sp) = source_part(&x.local) {
                out.push(tx(
                    sp,
                    format!(
                        "ExternalDataSource.{}.{}.{}",
                        name_of(obj_rel),
                        x.local,
                        x.text
                    ),
                ));
                continue;
            }
        }
        let k = format!("{ctx_key}.{}", x.local);
        let nested = child_objects(&k, x, obj_rel, root, parts, st, here)?;
        let mut extra = produced_types(x);
        extra.extend(nested);
        let fname = if k == "Table.Field" {
            "tableFields".to_string()
        } else {
            f
        };
        let node = record(
            &k,
            &fname,
            Some(x.kid("Properties").unwrap_or(&blank)),
            st,
            extra,
            x.kid("InternalInfo"),
            here,
        );
        out.push(uuid_first(node, x.attr("uuid")));
    }
    Ok(out)
}

fn true_flags(x: Option<&Element>) -> Vec<String> {
    x.map(|x| {
        x.kids_named("Flag")
            .filter(|g| g.text == "true")
            .map(|g| g.attr("ref").unwrap_or("undefined").to_string())
            .collect()
    })
    .unwrap_or_default()
}

fn predefined_node(
    ctx_key: &str,
    cls: &Element,
    root: &Path,
    rel: Option<&str>,
    st: &mut State,
) -> Result<Vec<N>> {
    let Some(rel) = rel else { return Ok(vec![]) };
    let doc = parse_rel(root, rel)?;
    let code_type = if cls.kid("Properties").and_then(|p| p.kid_text("CodeType")) == Some("Number")
    {
        "core:NumberValue"
    } else {
        "core:StringValue"
    };
    let typed_code = cls.local == "Catalog" || cls.local == "ChartOfCalculationTypes";
    let nested_name = if cls.local == "ChartOfAccounts" {
        "childItems"
    } else {
        "content"
    };
    let pctx = format!("{ctx_key}.Predefined");
    #[allow(clippy::too_many_arguments)] // a recursive helper: its state is passed down as is
    fn item(
        it: &Element,
        f: &str,
        cls: &Element,
        pctx: &str,
        code_type: &str,
        typed_code: bool,
        nested_name: &str,
        st: &mut State,
    ) -> N {
        let props: Vec<Prop> = record_props(it)
            .into_iter()
            .filter(|p| p.local != "id" && p.local != "ChildItems")
            .collect();
        let mut nodes = Vec::new();
        for p in &props {
            if let (Some(e), true) = (p.el, p.local == "Code" && typed_code) {
                st.xsi = true;
                let t = e.attr("type").and_then(typed).unwrap_or(code_type);
                nodes.push(el("code", xsi(t), vec![tx("value", e.text.clone())], None));
                continue;
            }
            if p.local == "AccountingFlags" && p.el.is_some() {
                nodes.extend(
                    true_flags(p.el)
                        .into_iter()
                        .map(|r| tx("accountingFlags", r)),
                );
                continue;
            }
            if let Some(e) = p.el.filter(|_| p.local == "ExtDimensionTypes") {
                for d in e.kids_named("ExtDimensionType") {
                    let mut c = vec![tx("characteristicType", d.attr("name").unwrap_or(""))];
                    if d.kid_text("Turnover") == Some("true") {
                        c.push(tx("turnover", "true"));
                    }
                    c.extend(
                        true_flags(d.kid("AccountingFlags"))
                            .into_iter()
                            .map(|r| tx("extDimensionAccountingFlags", r)),
                    );
                    nodes.push(ch("extDimensionTypes", c));
                }
                continue;
            }
            if p.local == "ExtensionState" && p.el.is_some_and(|e| e.text == "Native") {
                continue;
            }
            if let Some(e) = p.el.filter(|_| p.local == "ExtensionState") {
                st.xsi = true;
                st.ext = true;
                nodes.push(el(
                    "extension",
                    xsi("mdclassExtension:PredefinedItemExtension"),
                    vec![tx("state", e.text.clone())],
                    None,
                ));
                continue;
            }
            if p.local == "Type"
                && p.el.is_some_and(|e| e.children.is_empty())
                && cls.local == "ChartOfCharacteristicTypes"
            {
                nodes.push(empty("type"));
                continue;
            }
            nodes.extend(convert_prop(pctx, p, st));
        }
        if let Some(c) = it.kid("ChildItems") {
            for ci in c.kids_named("Item") {
                nodes.push(item(
                    ci,
                    nested_name,
                    cls,
                    pctx,
                    code_type,
                    typed_code,
                    nested_name,
                    st,
                ));
            }
        }
        el(
            f,
            vec![a("id", it.attr("id").unwrap_or("undefined"))],
            ordered(pctx, nodes, 0),
            None,
        )
    }
    let items: Vec<N> = doc
        .kids_named("Item")
        .map(|it| {
            item(
                it,
                "items",
                cls,
                &pctx,
                code_type,
                typed_code,
                nested_name,
                st,
            )
        })
        .collect();
    Ok(if items.is_empty() {
        vec![]
    } else {
        vec![ch("predefined", items)]
    })
}

fn exchange_content(root: &Path, rel: Option<&str>, st: &mut State) -> Result<Vec<N>> {
    let Some(rel) = rel else { return Ok(vec![]) };
    let doc = parse_rel(root, rel)?;
    let modified: HashSet<String> = doc
        .kid("ExtensionProperty")
        .map(|e| {
            e.kids_named("Item")
                .filter(|i| i.kid_text("State") == Some("Modify"))
                .map(|i| i.kid_text("Metadata").unwrap_or("undefined").to_string())
                .collect()
        })
        .unwrap_or_default();
    Ok(doc
        .kids_named("Item")
        .map(|i| {
            let ar = i.kid_text("AutoRecord");
            let md = i.kid_text("Metadata").unwrap_or("").to_string();
            let m = modified.contains(&md);
            if m {
                st.xsi = true;
                st.ext = true;
            }
            let mut c = vec![tx("mdObject", md)];
            if let Some(ar) = ar {
                if !ar.is_empty() && ar != "Deny" {
                    c.push(tx("autoRecord", ar));
                }
            }
            if m {
                c.push(el(
                    "extension",
                    xsi("mdclassExtension:ExchangePlanContentItemExtension"),
                    vec![tx("mdObject", "Extended")],
                    None,
                ));
            }
            ch("content", c)
        })
        .collect())
}

fn picture_extras(root: &Path, rel: Option<&str>) -> Result<Vec<N>> {
    let Some(rel) = rel else { return Ok(vec![]) };
    let doc = parse_rel(root, rel)?;
    let Some(tp) = doc.kid("Picture").unwrap_or(&doc).kid("TransparentPixel") else {
        return Ok(vec![]);
    };
    let xy = ["x", "y"]
        .iter()
        .filter_map(|n| {
            tp.attr(n)
                .filter(|v| !v.is_empty() && *v != "0")
                .map(|v| tx(*n, v))
        })
        .collect();
    Ok(vec![ch("transparentPixel", xy)])
}

fn aggregates_node(root: &Path, rel: Option<&str>, st: &mut State) -> Result<Vec<N>> {
    let Some(rel) = rel else { return Ok(vec![]) };
    let doc = parse_rel(root, rel)?;
    let items = doc
        .kids_named("Aggregate")
        .map(|ag| {
            let mut c = Vec::new();
            if let Some(u) = ag.kid_text("Use") {
                if !u.is_empty() && u != "Auto" {
                    c.push(tx("use", u));
                }
            }
            if let Some(p) = ag.kid("Periodicity") {
                c.push(tx("periodicity", p.text.clone()));
            }
            if let Some(ds) = ag.kid("Dimensions") {
                c.extend(
                    ds.kids_named("Dimension")
                        .filter(|d| d.text == "true")
                        .map(|d| tx("dimensions", d.attr("ref").unwrap_or("undefined"))),
                );
            }
            el(
                "aggregates",
                vec![a("id", ag.attr("id").unwrap_or("undefined"))],
                c,
                None,
            )
        })
        .collect();
    st.xsi = true;
    st.aggregates = true;
    Ok(vec![el(
        "aggregates",
        xsi("aggregates:AccumulationRegisterAggregates"),
        items,
        None,
    )])
}

fn parent_data_source(obj_rel: &str) -> Vec<N> {
    let p: Vec<&str> = obj_rel.split('/').collect();
    if p[0] != "ExternalDataSources" || p.len() != 4 {
        return vec![];
    }
    vec![tx(
        "parentDataSource",
        format!("ExternalDataSource.{}", p[1]),
    )]
}

fn parent_subsystem(obj_rel: &str) -> Vec<N> {
    let p: Vec<&str> = obj_rel.split('/').collect();
    if p[0] != "Subsystems" || p.len() < 4 {
        return vec![];
    }
    let chain: Vec<String> = (1..p.len() - 2)
        .step_by(2)
        .map(|i| format!("Subsystem.{}", p[i]))
        .collect();
    vec![tx("parentSubsystem", chain.join("."))]
}

/// Converter entry: descriptor `rel` (+ folded `parts`) -> .mdo bytes.
pub fn xml_to_mdo(root: &Path, rel: &str, parts: &[String]) -> Result<Vec<u8>> {
    if rel == "Configuration.xml" {
        return crate::to_edt::configuration::configuration_to_edt(root, rel, parts);
    }
    Ok(serialize_edt(&mdo_tree(root, rel, parts)?))
}

/// The `.mdo` tree of one object's XML description (not of Configuration.xml).
pub fn mdo_tree(root: &Path, rel: &str, parts: &[String]) -> Result<N> {
    let doc = parse_rel(root, rel)?;
    let blank = Element::default();
    let cls = doc
        .children
        .iter()
        .find(|c| c.attr("uuid").is_some())
        .or(doc.children.first())
        .unwrap_or(&blank);
    let obj_rel = &rel[..rel.len() - 4];
    let mut st = State {
        root: Some(root.to_path_buf()),
        obj_rel: obj_rel.into(),
        ..Default::default()
    };
    let find = |s: &str| {
        let w = format!("{obj_rel}/Ext/{s}");
        parts.iter().find(|p| **p == w).map(String::as_str)
    };
    let mut extra = produced_types(cls);
    extra.extend(contained_objects(cls));
    extra.extend(help_node(root, find("Help.xml"))?);
    extra.extend(predefined_node(
        &cls.local,
        cls,
        root,
        find("Predefined.xml"),
        &mut st,
    )?);
    extra.extend(child_objects(
        &cls.local, cls, obj_rel, root, parts, &mut st, false,
    )?);
    extra.extend(parent_subsystem(obj_rel));
    extra.extend(parent_data_source(obj_rel));
    extra.extend(exchange_content(root, find("Content.xml"), &mut st)?);
    extra.extend(picture_extras(root, find("Picture.xml"))?);
    extra.extend(aggregates_node(root, find("Aggregates.xml"), &mut st)?);
    let mut body = record(
        &cls.local,
        &format!("mdclass:{}", cls.local),
        cls.kid("Properties"),
        &mut st,
        extra,
        cls.kid("InternalInfo"),
        false,
    );
    let core = !st.ext || String::from_utf8_lossy(&serialize_edt(&body)).contains("\"core:");
    let mut xmlns = vec![];
    if st.xsi {
        xmlns.push(a("xmlns:xsi", NS_XSI));
        if st.aggregates {
            xmlns.push(a("xmlns:aggregates", "http://g5.1c.ru/v8/dt/aggregates"));
        }
        if core {
            xmlns.push(a("xmlns:core", NS_CORE));
        }
        if st.form {
            xmlns.push(a("xmlns:form", "http://g5.1c.ru/v8/dt/form"));
        }
        xmlns.push(a("xmlns:mdclass", NS_MDCLASS));
        if st.ext {
            xmlns.push(a("xmlns:mdclassExtension", EXT_NS));
        }
    } else {
        xmlns.push(a("xmlns:mdclass", NS_MDCLASS));
    }
    let this_node = cls
        .kid("InternalInfo")
        .and_then(|i| i.kid_text("ThisNode"))
        .map(String::from);
    let base = body
        .attrs
        .iter()
        .find(|(k, _)| k == "extendedConfigurationObject")
        .cloned();
    xmlns.push(a("uuid", cls.attr("uuid").unwrap_or("undefined")));
    if let Some(b) = base {
        xmlns.push(b);
    }
    if let Some(t) = this_node {
        xmlns.push(a("thisNode", t));
    }
    body.attrs = xmlns;
    Ok(body)
}
