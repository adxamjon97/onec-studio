//! Port of tools/edt-xml/mdo-rev.mjs: EDT object descriptor (X.mdo) -> Configurator XML (X.xml) plus
//! the parts EDT folds into the .mdo (Help, Predefined, Content, Picture, form/template descriptors).
use crate::common::shape::{lc, value_map};
use crate::common::warn::warn;
use crate::to_edt::form::{compat_num, format_for};
use crate::tree::parse::{self, Element};
use crate::tree::write::{a, el, serialize_cfg, N};
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

pub const ADOPTED: &str = "^A";

fn load_rev() -> Map<String, Value> {
    let gz: &[u8] = include_bytes!("../../data/schema-mdo-rev.json.gz");
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("mdo-rev schema");
    let mut m = serde_json::from_str::<Value>(&s)
        .expect("mdo-rev json")
        .as_object()
        .cloned()
        .unwrap_or_default();
    patch_rev(&mut m);
    m
}

/// What the learned schema got wrong for dumps it had few samples of: 8.5 external forms write
/// `UseInInterfaceCompatibilityMode` always (learned as rarely written, from the configurations' forms), 8.5.4
/// reports have `MainAnalyticsSystemSchema`.
fn patch_rev(m: &mut Map<String, Value>) {
    // 8.5.4 (2.22): the report's analytics schema, right after its data composition schema
    if let Some(r) = m.get_mut("Report").and_then(|r| r.as_object_mut()) {
        if let Some(Value::Array(order)) = r.get_mut("xmlOrder") {
            if !order.iter().any(|x| x == "MainAnalyticsSystemSchema") {
                let at = order.iter().position(|x| x == "MainDataCompositionSchema").map_or(order.len(), |i| i + 1);
                order.insert(at, Value::from("MainAnalyticsSystemSchema"));
            }
        }
        if let Some(props) = r.get_mut("props").and_then(|p| p.as_object_mut()) {
            props.entry("MainAnalyticsSystemSchema").or_insert_with(|| {
                serde_json::json!({"names": "MainAnalyticsSystemSchema", "shape": "text", "shapes": ["text", "empty"],
                    "absentIn": ["2.20", "2.21"], "def": {"n": "MainAnalyticsSystemSchema"}})
            });
        }
    }
    // the platform writes the synonym of every object, an empty one too (49 of 41 000 in УТ 11): learned samples
    // without an empty one left no default, and EDT keeps nothing for it
    for v in m.values_mut() {
        if let Some(o) = v.get_mut("props").and_then(|p| p.get_mut("Synonym")).and_then(|s| s.as_object_mut()) {
            if o.get("def").map_or(true, |d| d.is_null()) {
                o.insert("def".into(), serde_json::json!({"n": "Synonym"}));
            }
        }
    }
    let fallback = m.get("DataProcessor.Form").and_then(|f| f.get("props")).and_then(|p| p.get("UseInInterfaceCompatibilityMode")).cloned();
    for k in ["ExternalDataProcessor.Form", "ExternalReport.Form"] {
        if let Some(props) = m.get_mut(k).and_then(|f| f.get_mut("props")).and_then(|p| p.as_object_mut()) {
            if !props.contains_key("UseInInterfaceCompatibilityMode") {
                if let Some(p) = fallback.clone() {
                    props.insert("UseInInterfaceCompatibilityMode".into(), p);
                }
            }
            if let Some(o) = props.get_mut("UseInInterfaceCompatibilityMode").and_then(|p| p.as_object_mut()) {
                o.remove("defRare");
            }
        }
    }
}

#[derive(Default)]
struct G {
    target_fmt: String,
    predef_mode: bool,
    object_name: String,
    object_owner: Option<String>,
    src_root: PathBuf,
    picture_cache: HashMap<String, bool>,
    records_cache: HashMap<String, Option<Value>>,
    completed: HashSet<String>,
    fmt_by_src: HashMap<PathBuf, String>,
}
/// Схема разобрана один раз на процесс; у потока - своя копия ссылок, в которую дописываются достроенные контексты.
static BASE: LazyLock<Vec<(String, Arc<Value>)>> =
    LazyLock::new(|| load_rev().into_iter().map(|(k, v)| (k, Arc::new(v))).collect());
#[derive(Clone)]
struct Rev {
    list: Vec<(String, Arc<Value>)>,
    at: HashMap<String, usize>,
}
fn new_rev() -> Rev {
    let list = BASE.clone();
    let at = list.iter().enumerate().map(|(i, (k, _))| (k.clone(), i)).collect();
    Rev { list, at }
}
thread_local! {
    static REV: RefCell<Option<Rev>> = const { RefCell::new(None) };
    static GL: RefCell<G> = RefCell::new(G { target_fmt: "2.20".into(), ..Default::default() });
}
fn with_rev<R>(f: impl FnOnce(&mut Rev) -> R) -> R {
    REV.with(|r| f(r.borrow_mut().get_or_insert_with(new_rev)))
}
pub(crate) fn rev_get(k: &str) -> Option<Arc<Value>> {
    with_rev(|r| r.at.get(k).map(|&i| r.list[i].1.clone()))
}
fn rev_has(k: &str) -> bool {
    with_rev(|r| r.at.contains_key(k))
}
fn rev_set(k: &str, v: Value) {
    with_rev(|r| match r.at.get(k) {
        Some(&i) => r.list[i].1 = Arc::new(v),
        None => {
            r.at.insert(k.into(), r.list.len());
            r.list.push((k.into(), Arc::new(v)));
        }
    })
}
fn rev_keys() -> Vec<String> {
    with_rev(|r| r.list.iter().map(|(k, _)| k.clone()).collect())
}
fn rev_entries() -> Vec<(String, Arc<Value>)> {
    with_rev(|r| r.list.clone())
}
fn g<R>(f: impl FnOnce(&mut G) -> R) -> R {
    GL.with(|x| f(&mut x.borrow_mut()))
}

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(n)) => n.as_f64() != Some(0.0),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn num(v: Option<&Value>) -> f64 {
    v.and_then(|v| v.as_f64()).unwrap_or(0.0)
}

// ---------------------------------------------------------------- format of the project

static RUNTIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^Runtime-Version:\s*(\d+\.\d+\.\d+)").unwrap());
/// modes.mjs formatOfProject: the format of the project's platform (PROJECT.PMF), else of its compatibility mode.
pub fn format_of_project(src: &Path, compat: i64) -> String {
    if let Ok(t) = std::fs::read_to_string(src.join("..").join("DT-INF").join("PROJECT.PMF")) {
        if let Some(c) = RUNTIME.captures(&t) {
            // 8.5.4 dumps are 2.22: the version stays (an 8.5.4 dump written as 2.21 loses its properties)
            let n = compat_num(&c[1]);
            return if n >= 8_005_004 { "2.22".into() } else { format_for(n).into() };
        }
    }
    format_for(compat).into()
}
pub fn project_format(src: &Path) -> String {
    if let Some(f) = g(|g| g.fmt_by_src.get(src).cloned()) {
        return f;
    }
    let mut n = 8_003_027;
    if let Ok(t) = std::fs::read_to_string(src.join("Configuration").join("Configuration.mdo")) {
        if let Some(c) = crate::re!(r"<compatibilityMode>(\d+\.\d+\.\d+)<")
            .captures(&t)
        {
            n = compat_num(&c[1]);
        }
    }
    let f = format_of_project(src, n);
    g(|g| g.fmt_by_src.insert(src.to_path_buf(), f.clone()));
    f
}
fn absent_here(info: &Value) -> bool {
    let t = g(|g| g.target_fmt.clone());
    strs(info.get("absentIn")).contains(&t)
}

pub fn is_extension_project(src: &Path) -> bool {
    std::fs::read_to_string(src.join("Configuration").join("Configuration.mdo"))
        .map(|t| t.contains("\n  <objectBelonging>Adopted</objectBelonging>"))
        .unwrap_or(false)
}
pub fn picture_transparent(mdo: &str, extension: bool) -> bool {
    mdo.contains("<transparentPixel")
        || (extension && !mdo.contains("\n  <objectBelonging>Adopted</objectBelonging>"))
}
fn transparent_picture(r: &str) -> bool {
    if r.starts_with("StdPicture.") {
        return true;
    }
    let Some(name) = r.strip_prefix("CommonPicture.") else {
        return false;
    };
    if let Some(v) = g(|g| g.picture_cache.get(name).copied()) {
        return v;
    }
    let root = g(|g| g.src_root.clone());
    let f = root
        .join("CommonPictures")
        .join(name)
        .join(format!("{name}.mdo"));
    // an object's picture (a subsystem's, a command's) is transparent only by its transparent pixel, an
    // extension's own one too: EDT exports it with LoadTransparent=false (ST-33); a form's picture of an
    // extension follows form.rs
    let v = std::fs::read_to_string(&f)
        .map(|t| picture_transparent(&t, false))
        .unwrap_or(false);
    g(|g| g.picture_cache.insert(name.into(), v));
    v
}

// ---------------------------------------------------------------- writing

fn fix_dynamic_names(n: &mut N, depth: usize) {
    if let Some((ns, local, pfx)) = n.dq.take() {
        let pfx = pfx.unwrap_or_else(|| format!("d{depth}p1"));
        n.attrs.insert(0, a(&format!("xmlns:{pfx}"), ns));
        n.text = Some(format!("{pfx}:{local}"));
    }
    for c in &mut n.children {
        fix_dynamic_names(c, depth + 1);
    }
}
pub fn serialize_xml(mut root: N) -> Vec<u8> {
    fix_dynamic_names(&mut root, 1);
    let fmt = g(|g| g.target_fmt.clone());
    for (k, v) in root.attrs.iter_mut() {
        if k == "version" && v == "2.20" {
            *v = fmt.clone();
        }
    }
    serialize_cfg(&mut root)
}

pub fn md_ns() -> Vec<(String, String)> {
    [
        ("xmlns", "http://v8.1c.ru/8.3/MDClasses"),
        ("xmlns:app", "http://v8.1c.ru/8.2/managed-application/core"),
        (
            "xmlns:cfg",
            "http://v8.1c.ru/8.1/data/enterprise/current-config",
        ),
        ("xmlns:cmi", "http://v8.1c.ru/8.2/managed-application/cmi"),
        ("xmlns:ent", "http://v8.1c.ru/8.1/data/enterprise"),
        (
            "xmlns:lf",
            "http://v8.1c.ru/8.2/managed-application/logform",
        ),
        ("xmlns:style", "http://v8.1c.ru/8.1/data/ui/style"),
        ("xmlns:sys", "http://v8.1c.ru/8.1/data/ui/fonts/system"),
        ("xmlns:v8", "http://v8.1c.ru/8.1/data/core"),
        ("xmlns:v8ui", "http://v8.1c.ru/8.1/data/ui"),
        ("xmlns:web", "http://v8.1c.ru/8.1/data/ui/colors/web"),
        ("xmlns:win", "http://v8.1c.ru/8.1/data/ui/colors/windows"),
        ("xmlns:xen", "http://v8.1c.ru/8.3/xcf/enums"),
        ("xmlns:xpr", "http://v8.1c.ru/8.3/xcf/predef"),
        ("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable"),
        ("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ("version", "2.20"),
    ]
    .iter()
    .map(|(k, v)| a(k, *v))
    .collect()
}
fn xs() -> (String, String) {
    a("xmlns:xs", "http://www.w3.org/2001/XMLSchema")
}
fn xsi_ns() -> (String, String) {
    a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance")
}
fn xr() -> (String, String) {
    a("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable")
}
fn ext_ns() -> (String, String) {
    a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops")
}

const NAME_TOKEN: &str = "\u{1}N\u{1}";
fn fill_name(v: &str) -> String {
    let n = g(|g| g.object_name.clone());
    v.split(NAME_TOKEN).collect::<Vec<_>>().join(&n)
}
fn js_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}
fn from_template(t: &Value) -> N {
    let attrs = t
        .get("a")
        .and_then(|x| x.as_array())
        .map(|l| {
            l.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((
                        p.first()?.as_str()?.to_string(),
                        fill_name(&p.get(1).map(js_text).unwrap_or_default()),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let has_c = t.get("c").is_some_and(|c| !c.is_null());
    let children = t
        .get("c")
        .and_then(|c| c.as_array())
        .map(|c| c.iter().map(from_template).collect())
        .unwrap_or_default();
    let text = if has_c {
        None
    } else {
        t.get("t")
            .filter(|x| !x.is_null())
            .map(|x| fill_name(&js_text(x)))
    };
    el(
        t.get("n").and_then(|x| x.as_str()).unwrap_or(""),
        attrs,
        children,
        text,
    )
}
fn text(name: &str, v: Option<&str>) -> N {
    el(
        name,
        vec![],
        vec![],
        v.filter(|s| !s.is_empty()).map(String::from),
    )
}
fn empty(name: &str) -> N {
    el(name, vec![], vec![], None)
}

// ---------------------------------------------------------------- types and values

const CURRENT_CONFIG: &str = "http://v8.1c.ru/8.1/data/enterprise/current-config";
struct XType {
    tag: String,
    text: String,
    dq: Option<(String, String, Option<String>)>,
}
static EXT_TYPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^External(DataProcessor|Report)\.(.+)$").unwrap());

fn xml_type(name: &str) -> XType {
    let ns = |ns: &str, local: &str, pfx: Option<&str>| XType {
        tag: "v8:Type".into(),
        text: String::new(),
        dq: Some((ns.into(), local.into(), pfx.map(String::from))),
    };
    match name {
        "SpreadsheetDocument" => {
            return ns("http://v8.1c.ru/8.2/data/spreadsheet", name, Some("mxl"))
        }
        "DataCompositionSettingsComposer" => {
            return ns(
                "http://v8.1c.ru/8.1/data-composition-system/settings",
                "SettingsComposer",
                Some("dcsset"),
            )
        }
        "Chart" => return ns("http://v8.1c.ru/8.2/data/chart", name, None),
        "FormattedDocument" => {
            return ns(
                "http://v8.1c.ru/8.2/data/formatted-document",
                name,
                Some("fd"),
            )
        }
        _ => {}
    }
    if let Some(m) = EXT_TYPE.captures(name) {
        return XType {
            tag: "v8:Type".into(),
            text: format!("cfg:External{}Object.{}", &m[1], &m[2]),
            dq: None,
        };
    }
    let types = rev_get("@types").unwrap_or_else(|| Arc::new(Value::Null));
    if let Some(dot) = name.find('.') {
        let k = types.get(format!("{}.", &name[..dot]));
        let tag = k
            .and_then(|k| k.get("tag"))
            .and_then(|v| v.as_str())
            .unwrap_or("v8:Type")
            .to_string();
        let pfx = k
            .and_then(|k| k.get("pfx"))
            .and_then(|v| v.as_str())
            .unwrap_or("cfg")
            .to_string();
        let pm = g(|g| g.predef_mode);
        let dq = if pm && pfx == "cfg" {
            Some((CURRENT_CONFIG.to_string(), name.to_string(), None))
        } else {
            None
        };
        return XType {
            tag,
            text: format!("{pfx}:{name}"),
            dq,
        };
    }
    if let Some(k) = types.get(name) {
        return XType {
            tag: k.get("tag").and_then(|v| v.as_str()).unwrap_or("").into(),
            text: k.get("text").and_then(|v| v.as_str()).unwrap_or("").into(),
            dq: None,
        };
    }
    XType {
        tag: "v8:Type".into(),
        text: format!("v8:{name}"),
        dq: None,
    }
}

fn type_nodes(name: &str, e: &Element) -> N {
    let mut out = Vec::new();
    for c in &e.children {
        if c.local == "types" {
            let t = xml_type(&c.text);
            let mut n = text(&t.tag, Some(&t.text));
            n.dq = t.dq;
            out.push(n);
        } else if c.local == "typeId" {
            out.push(text("v8:TypeId", Some(&c.text)));
        }
    }
    let kt = |q: &Element, n: &str| q.kid_text(n).map(String::from);
    if let Some(q) = e.kid("numberQualifiers") {
        out.push(el(
            "v8:NumberQualifiers",
            vec![],
            vec![
                text("v8:Digits", Some(&kt(q, "precision").unwrap_or("0".into()))),
                text(
                    "v8:FractionDigits",
                    Some(&kt(q, "scale").unwrap_or("0".into())),
                ),
                text(
                    "v8:AllowedSign",
                    Some(if q.kid_text("nonNegative") == Some("true") {
                        "Nonnegative"
                    } else {
                        "Any"
                    }),
                ),
            ],
            None,
        ));
    }
    if let Some(q) = e.kid("stringQualifiers") {
        out.push(el(
            "v8:StringQualifiers",
            vec![],
            vec![
                text("v8:Length", Some(&kt(q, "length").unwrap_or("0".into()))),
                text(
                    "v8:AllowedLength",
                    Some(if q.kid_text("fixed") == Some("true") {
                        "Fixed"
                    } else {
                        "Variable"
                    }),
                ),
            ],
            None,
        ));
    }
    if let Some(q) = e.kid("dateQualifiers") {
        out.push(el(
            "v8:DateQualifiers",
            vec![],
            vec![text(
                "v8:DateFractions",
                Some(&kt(q, "dateFractions").unwrap_or("DateTime".into())),
            )],
            None,
        ));
    }
    if let Some(q) = e.kid("binaryDataQualifiers") {
        out.push(el(
            "v8:BinaryDataQualifiers",
            vec![],
            vec![
                text("v8:Length", Some(&kt(q, "length").unwrap_or("0".into()))),
                text(
                    "v8:AllowedLength",
                    Some(if q.kid_text("fixed") == Some("true") {
                        "Fixed"
                    } else {
                        "Variable"
                    }),
                ),
            ],
            None,
        ));
    }
    el(name, vec![], out, None)
}

fn type_from_extension(name: &str, te: &Element, ctx_key: &str) -> N {
    let items: Vec<&Element> = te.kids_named("types").collect();
    let states: HashSet<String> = items
        .iter()
        .map(|t| t.kid_text("state").unwrap_or("Checked").to_string())
        .collect();
    if states.len() > 1 {
        warn(
            "guess",
            "mdo-rev-mixed-type-extension",
            &format!("{ctx_key}: Checked and Extended types in one type, all written as added"),
        );
    }
    let mut fake = te.clone();
    fake.children = items
        .iter()
        .filter_map(|t| t.kid("type"))
        .map(|t| {
            let mut t = t.clone();
            t.name = "types".into();
            t.local = "types".into();
            t
        })
        .collect();
    fake.children
        .extend(te.children.iter().filter(|c| c.local != "types").cloned());
    let t = type_nodes(name, &fake);
    if !states.contains("Extended") {
        return t;
    }
    el(
        name,
        vec![a("xsi:type", "xr:ExtendedProperty")],
        vec![el(
            "xr:ExtendValue",
            vec![a("xsi:type", "v8:TypeDescription")],
            t.children,
            None,
        )],
        None,
    )
}

pub fn color_ref_back(v: &str) -> String {
    let Some(i) = v.find('.') else {
        return v.into();
    };
    let p = &v[..i];
    let b = match p {
        "Web" => "web".to_string(),
        "Style" => "style".into(),
        "Windows" => "win".into(),
        "System" => "sys".into(),
        "Palette" => "pal".into(),
        _ => p.to_lowercase(),
    };
    format!("{b}:{}", &v[i + 1..])
}
fn hex2(n: Option<&str>) -> String {
    let v: f64 = n.and_then(|s| s.parse().ok()).unwrap_or(0.0);
    format!("{:02X}", v as i64)
}

pub fn ui_node(name: &str, e: &Element, t: &str) -> N {
    let blank = Element::default();
    let inner = e.kid("value").unwrap_or(&blank);
    if t == "core:ColorValue" {
        let v = if inner.attr("type") == Some("core:ColorRef") {
            color_ref_back(inner.kid_text("color").unwrap_or(""))
        } else {
            format!(
                "#{}{}{}",
                hex2(inner.kid_text("red")),
                hex2(inner.kid_text("green")),
                hex2(inner.kid_text("blue"))
            )
        };
        return el(name, vec![a("xsi:type", "v8ui:Color")], vec![], Some(v));
    }
    if t == "core:BorderValue" {
        let w = inner.kid_text("width").unwrap_or("0");
        return el(
            name,
            vec![a("xsi:type", "v8ui:Border"), a("width", w)],
            vec![el(
                "v8ui:style",
                vec![a("xsi:type", "v8ui:ControlBorderType")],
                vec![],
                Some(inner.kid_text("style").unwrap_or("WithoutBorder").into()),
            )],
            None,
        );
    }
    let it = inner.attr("type");
    let is_ref = it == Some("core:FontRef");
    let mut at = vec![a("xsi:type", "v8ui:Font")];
    let gv = |n: &str| inner.kid_text(n);
    if is_ref {
        at.push(a("ref", color_ref_back(gv("font").unwrap_or(""))));
    }
    if let Some(f) = gv("faceName") {
        at.push(a("faceName", f));
    }
    if let Some(h) = gv("height") {
        at.push(a("height", h.strip_suffix(".0").unwrap_or(h)));
    } else if it == Some("core:FontDef") {
        at.push(a("height", "0"));
    }
    for n in ["bold", "italic", "underline", "strikeout"] {
        if let Some(v) = gv(n) {
            at.push(a(n, v));
        } else if !is_ref {
            at.push(a(n, "false"));
        }
    }
    let kind = if is_ref {
        if gv("font").is_some_and(|f| f.starts_with("Windows.") || f.starts_with("System.")) {
            "WindowsFont"
        } else {
            "StyleItem"
        }
    } else if it == Some("core:AutoFont") {
        "Auto"
    } else {
        "Absolute"
    };
    at.push(a("kind", kind));
    if let Some(s) = gv("scale") {
        at.push(a("scale", s));
    } else if !is_ref {
        at.push(a("scale", "100"));
    }
    el(name, at, vec![], None)
}

pub fn typed_node(name: &str, e: &Element) -> Option<N> {
    let t = e.attr("type").unwrap_or("");
    if t == "core:UndefinedValue" {
        return Some(el(name, vec![a("xsi:nil", "true")], vec![], None));
    }
    if t == "core:FixedArrayValue" {
        return Some(el(
            name,
            vec![a("xsi:type", "v8:FixedArray")],
            e.kids_named("values")
                .map(|v| {
                    if v.attr("type").is_some() {
                        typed_node("v8:Value", v).unwrap_or_else(|| empty("v8:Value"))
                    } else {
                        el("v8:Value", vec![], vec![], Some(v.text.clone()))
                    }
                })
                .collect(),
            None,
        ));
    }
    if matches!(t, "core:ColorValue" | "core:FontValue" | "core:BorderValue") {
        return Some(ui_node(name, e, t));
    }
    if t == "core:ColorRef" {
        return Some(el(
            name,
            vec![],
            vec![],
            Some(color_ref_back(e.kid_text("color").unwrap_or(""))),
        ));
    }
    if t == "core:ColorDef" {
        return Some(el(
            name,
            vec![],
            vec![],
            Some(format!(
                "#{}{}{}",
                hex2(e.kid_text("red")),
                hex2(e.kid_text("green")),
                hex2(e.kid_text("blue"))
            )),
        ));
    }
    let b: Option<(String, &str)> = match t {
        "core:StringValue" => Some(("xs:string".into(), "")),
        "core:BooleanValue" => Some(("xs:boolean".into(), "false")),
        "core:NumberValue" => Some(("xs:decimal".into(), "")),
        "core:DateValue" => Some(("xs:dateTime".into(), "")),
        "core:ReferenceValue" => Some(("xr:DesignTimeRef".into(), "")),
        "form:AccountTypeValue" => Some(("ent:AccountType".into(), "Active")),
        _ => rev_get("@valueTypes").and_then(|m| {
            m.get(t)
                .and_then(|v| v.as_str())
                .map(|s| (s.to_string(), ""))
        }),
    };
    let (bt, d) = b?;
    let v = e.kid_text("value").unwrap_or(d);
    Some(el(
        name,
        vec![a("xsi:type", bt)],
        vec![],
        if v.is_empty() { None } else { Some(v.into()) },
    ))
}

fn back_map(local: &str, v: &str) -> String {
    for cand in ["PlatformApplication", "MobilePlatformApplication"] {
        if value_map(local, cand) == Some(v) {
            return cand.into();
        }
    }
    v.into()
}

// ---------------------------------------------------------------- records

fn def_for<'a>(info: &'a Value, disc: Option<&str>) -> Option<&'a Value> {
    if let Some(d) = disc {
        if let Some(v) = info
            .get("defBy")
            .and_then(|m| m.get(d))
            .filter(|v| truthy(Some(v)))
        {
            return Some(v);
        }
    }
    info.get("def").filter(|v| !v.is_null())
}
fn feature_for(ctx_key: &str, local: &str) -> String {
    match (ctx_key, local) {
        ("@ChoiceParameterLinks", "DataPath") | ("@LinkByType", "DataPath") => "field".into(),
        ("@ChoiceParameterLinks", "ValueChange") => "changeMode".into(),
        ("@Picture", "Ref") => "picture".into(),
        _ => lc(local),
    }
}
const STRUCTURE: [&str; 10] = [
    "extension",
    "producedTypes",
    "containedObjects",
    "help",
    "predefined",
    "content",
    "aggregates",
    "parentSubsystem",
    "parentDataSource",
    "transparentPixel",
];

pub fn ext_evidence(edt: &Element) -> HashSet<String> {
    let mut ev: HashSet<String> = edt
        .children
        .iter()
        .map(|e| e.local.to_lowercase())
        .collect();
    if let Some(b) = edt.kid("extension") {
        for e in &b.children {
            let l = e.local.to_lowercase();
            ev.insert(l.strip_suffix("extension").unwrap_or(&l).to_string());
        }
    }
    if edt.attr("extendedConfigurationObject").is_some() {
        ev.insert("extendedconfigurationobject".into());
    }
    ev
}

fn record_nodes(ctx_key: &str, edt: &Element) -> (Vec<(String, String)>, Vec<N>) {
    let mut attrs = Vec::new();
    let mut nodes = Vec::new();
    let Some(c) = rev_get(ctx_key) else {
        if !edt.children.is_empty() {
            warn("drop", "mdo-rev-unseen-context", ctx_key);
        }
        return (attrs, nodes);
    };
    if ctx_key == "@Characteristics" {
        return (vec![], characteristic_nodes(&c, edt));
    }
    let props = c.get("props").cloned().unwrap_or(Value::Null);
    let disc = if props
        .get("name")
        .and_then(|n| n.get("attr"))
        .is_some_and(|v| truthy(Some(v)))
    {
        edt.kid_text("name").map(String::from)
    } else {
        None
    };
    let ad = ctx_key.ends_with(ADOPTED);
    let evs = if ad {
        ext_evidence(edt)
    } else {
        HashSet::new()
    };
    let blk = edt.kid("extension");
    let order = strs(c.get("xmlOrder"));
    for p in &order {
        let info = props.get(p).cloned().unwrap_or(Value::Null);
        let f = feature_for(ctx_key, p);
        let es: Vec<&Element> = edt.children.iter().filter(|e| e.local == f).collect();
        let names = info
            .get("names")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if ad {
            let ev = info.get("ev");
            let keep = if evs.contains(&f.to_lowercase()) {
                ev.and_then(|e| e.get("with")) != Some(&Value::Bool(false))
            } else if let Some(by) = ev
                .and_then(|e| e.get("by"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                evs.contains(by)
            } else {
                truthy(ev.and_then(|e| e.get("without")))
            };
            if !keep {
                continue;
            }
            if p == "ExtendedConfigurationObject" {
                nodes.push(el(
                    &names,
                    vec![],
                    vec![],
                    edt.attr("extendedConfigurationObject").map(String::from),
                ));
                // 8.5.4: what to do when the base object is missing, right after it (no learned sample had it)
                if let Some(t) = edt.kid_text("actionOnConfigurationObjectMissing") {
                    if !order.iter().any(|o| o == "ActionOnConfigurationObjectMissing") {
                        nodes.push(el("ActionOnConfigurationObjectMissing", vec![], vec![], Some(t.to_string())));
                    }
                }
                continue;
            }
            if let Some(te) = blk.and_then(|b| b.kid(&format!("{f}Extension"))) {
                if !te.children.is_empty() {
                    nodes.push(type_from_extension(&names, te, ctx_key));
                }
                continue;
            }
        }
        if truthy(info.get("attr")) {
            let v = if let Some(e) = es.first() {
                Some(e.text.clone())
            } else {
                def_for(&info, disc.as_deref())
                    .and_then(|d| d.get("attr"))
                    .filter(|v| !v.is_null())
                    .map(js_text)
            };
            if let Some(v) = v {
                attrs.push((names, v));
            }
            continue;
        }
        if ctx_key == "@Picture" && p == "LoadTransparent" {
            nodes.push(el(
                &names,
                vec![],
                vec![],
                Some(
                    if transparent_picture(edt.kid_text("picture").unwrap_or("")) {
                        "true".into()
                    } else {
                        "false".into()
                    },
                ),
            ));
            continue;
        }
        if es.is_empty() {
            let d = if absent_here(&info) || (truthy(info.get("defRare")) && !ad) {
                None
            } else {
                def_for(&info, disc.as_deref())
            };
            if let Some(d) = d.filter(|d| truthy(Some(d))) {
                nodes.push(from_template(d));
            }
            continue;
        }
        nodes.extend(prop_nodes(ctx_key, p, &info, &es));
    }
    let mut taken: HashSet<String> = order.iter().map(|p| feature_for(ctx_key, p)).collect();
    if ad {
        taken.insert("actionOnConfigurationObjectMissing".into());
        // child objects are written by the own object's rules (child_objects): its kinds are not dropped
        if let Some(own) = rev_get(ctx_key.trim_end_matches(ADOPTED)) {
            if let Some(co) = own.get("co").and_then(|v| v.as_object()) {
                for (k, f) in co {
                    if let (true, Some(f)) = (k.starts_with("kind:"), f.as_str()) {
                        taken.insert(f.into());
                    }
                }
            }
        }
    }
    if let Some(co) = c.get("co").and_then(|v| v.as_object()) {
        for (k, f) in co {
            if k.starts_with("kind:") {
                if let Some(f) = f.as_str() {
                    taken.insert(f.into());
                }
            }
        }
    }
    for e in &edt.children {
        if !taken.contains(&e.local) && !STRUCTURE.contains(&e.local.as_str()) {
            warn(
                "drop",
                "mdo-rev-unknown-feature",
                &format!("{ctx_key} {}", e.local),
            );
        }
    }
    (attrs, nodes)
}

fn characteristic_nodes(c: &Value, edt: &Element) -> Vec<N> {
    let props = c.get("props").cloned().unwrap_or(Value::Null);
    let mut out: Vec<N> = Vec::new();
    let mut has_group = false;
    for p in strs(c.get("xmlOrder")) {
        let info = props.get(&p).cloned().unwrap_or(Value::Null);
        let es: Vec<&Element> = edt.children.iter().filter(|e| e.local == lc(&p)).collect();
        if p == "CharacteristicTypes" || p == "CharacteristicValues" {
            out.push(el(
                format!("xr:{p}"),
                vec![a(
                    "from",
                    es.first().map(|e| e.text.clone()).unwrap_or_default(),
                )],
                vec![],
                None,
            ));
            has_group = true;
            continue;
        }
        if !has_group {
            continue;
        }
        let gr = out.last_mut().unwrap();
        if es.is_empty() {
            if let Some(d) = info.get("def").filter(|d| truthy(Some(d))) {
                if !absent_here(&info) {
                    gr.children.push(from_template(d));
                }
            }
            continue;
        }
        gr.children
            .extend(prop_nodes("@Characteristics", &p, &info, &es));
    }
    out
}

fn records_elsewhere(p: &str) -> Option<Value> {
    if let Some(v) = g(|g| g.records_cache.get(p).cloned()) {
        return v;
    }
    let found = rev_entries()
        .into_iter()
        .filter_map(|(_, c)| c.get("props").and_then(|ps| ps.get(p)).cloned())
        .find(|i| {
            strs(i.get("shapes")).iter().any(|s| s == "records") && truthy(i.get("itemName"))
        });
    g(|g| g.records_cache.insert(p.into(), found.clone()));
    found
}

static VALUE_PROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^v|V)alue$").unwrap());
static XDTO_TYPE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^XDTO\w*Type$").unwrap());

fn prop_nodes(ctx_key: &str, p: &str, info: &Value, es: &[&Element]) -> Vec<N> {
    let name = info
        .get("names")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let shapes = strs(info.get("shapes"));
    let e0 = es[0];
    if let Some(t) = e0.attr("type") {
        if VALUE_PROP.is_match(p)
            || (p == "Color" && (t == "core:ColorDef" || t == "core:ColorRef"))
        {
            if let Some(n) = typed_node(&name, e0) {
                return vec![n];
            }
        }
    }
    if p == "XDTOPackages" {
        return vec![el(
            &name,
            vec![],
            es.iter()
                .map(|e| {
                    el(
                        "xr:Item",
                        vec![],
                        vec![
                            empty("xr:Presentation"),
                            text("xr:CheckState", Some("0")),
                            el(
                                "xr:Value",
                                vec![a(
                                    "xsi:type",
                                    if e.attr("type") == Some("core:ReferenceValue") {
                                        "xr:MDObjectRef"
                                    } else {
                                        "xs:string"
                                    },
                                )],
                                vec![],
                                e.kid_text("value")
                                    .filter(|s| !s.is_empty())
                                    .map(String::from),
                            ),
                        ],
                        None,
                    )
                })
                .collect(),
            None,
        )];
    }
    if XDTO_TYPE.is_match(p) {
        if let Some(nsu) = e0.kid("nsUri") {
            let ns = nsu.text.clone();
            let nm = e0.kid_text("name").unwrap_or("").to_string();
            let known = md_ns()
                .into_iter()
                .find(|(k, v)| k.starts_with("xmlns:") && *v == ns);
            let mut n = el(
                &name,
                vec![],
                vec![],
                known.as_ref().map(|(k, _)| format!("{}:{nm}", &k[6..])),
            );
            if known.is_none() {
                n.dq = Some((ns, nm, None));
            }
            return vec![n];
        }
    }
    if e0.kid("types").is_some()
        || e0.kid("typeId").is_some()
        || (info.get("shape").and_then(|v| v.as_str()) == Some("type") && !e0.children.is_empty())
    {
        return vec![type_nodes(&name, e0)];
    }
    if !e0.children.is_empty() {
        if p == "Headers" {
            return vec![el(
                &name,
                vec![a("xsi:type", "xr:ValueList")],
                es.iter()
                    .map(|e| {
                        el(
                            "xr:Item",
                            vec![],
                            vec![
                                empty("xr:Presentation"),
                                text("xr:CheckState", Some("0")),
                                el(
                                    "xr:Value",
                                    vec![a("xsi:type", "v8:KeyAndValue")],
                                    vec![
                                        el(
                                            "v8:Key",
                                            vec![a("xsi:type", "xs:string")],
                                            vec![],
                                            e.kid_text("key")
                                                .filter(|s| !s.is_empty())
                                                .map(String::from),
                                        ),
                                        el(
                                            "v8:Value",
                                            vec![a("xsi:type", "xs:string")],
                                            vec![],
                                            e.kid_text("value")
                                                .filter(|s| !s.is_empty())
                                                .map(String::from),
                                        ),
                                    ],
                                    None,
                                ),
                            ],
                            None,
                        )
                    })
                    .collect(),
                None,
            )];
        }
        if es
            .iter()
            .all(|e| e.children.len() == 2 && e.kid("key").is_some() && e.kid("value").is_some())
        {
            return vec![el(
                &name,
                vec![],
                es.iter()
                    .map(|e| {
                        el(
                            "v8:item",
                            vec![],
                            vec![
                                text("v8:lang", e.kid_text("key")),
                                text("v8:content", e.kid_text("value")),
                            ],
                            None,
                        )
                    })
                    .collect(),
                None,
            )];
        }
        let records = if shapes.iter().any(|s| s == "records") {
            Some(info.clone())
        } else {
            records_elsewhere(p)
        };
        if let Some(r) = records {
            if !shapes.iter().any(|s| s == "records") {
                warn(
                    "guess",
                    "mdo-rev-records-from-siblings",
                    &format!("{ctx_key} {p}: written as records of other contexts"),
                );
            }
            let item = r
                .get("itemName")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("item")
                .to_string();
            return vec![el(
                &name,
                vec![],
                es.iter()
                    .map(|e| {
                        let (at, ns) = record_nodes(&format!("@{p}"), e);
                        el(&item, at, ns, None)
                    })
                    .collect(),
                None,
            )];
        }
        if es.len() > 1 {
            warn(
                "drop",
                "mdo-rev-repeated-feature",
                &format!("{ctx_key} {p}: {} of {} left out", es.len() - 1, es.len()),
            );
        }
        let (_, ns) = record_nodes(&format!("@{p}"), e0);
        return vec![el(&name, vec![], ns, None)];
    }
    if shapes.iter().any(|s| s == "list") && !shapes.iter().any(|s| s == "text") {
        let (it, ia) = match info.get("item").and_then(|v| v.as_array()) {
            Some(arr) => (
                arr.first()
                    .and_then(|v| v.as_str())
                    .unwrap_or("xr:Item")
                    .to_string(),
                arr.get(1)
                    .and_then(|v| v.as_array())
                    .map(|l| {
                        l.iter()
                            .filter_map(|p| {
                                let p = p.as_array()?;
                                Some((
                                    p.first()?.as_str()?.to_string(),
                                    p.get(1).map(js_text).unwrap_or_default(),
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            ),
            None => ("xr:Item".into(), vec![]),
        };
        return vec![el(
            &name,
            vec![],
            es.iter()
                .map(|e| el(&it, ia.clone(), vec![], Some(back_map(p, &e.text))))
                .collect(),
            None,
        )];
    }
    let v = &e0.text;
    let xa: Vec<(String, String)> = info
        .get("xa")
        .and_then(|v| v.as_array())
        .map(|l| {
            l.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((
                        p.first()?.as_str()?.to_string(),
                        p.get(1).map(js_text).unwrap_or_default(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    vec![el(
        &name,
        xa,
        vec![],
        if v.is_empty() {
            None
        } else {
            Some(back_map(p, v))
        },
    )]
}

fn internal_info(
    ctx_key: &str,
    edt: &Element,
    names: &[String],
    this_node: Option<&str>,
) -> Vec<N> {
    let c = rev_get(ctx_key).unwrap_or_else(|| Arc::new(Value::Null));
    let types_list: Vec<&Element> = edt
        .kid("producedTypes")
        .map(|p| p.children.iter().collect())
        .unwrap_or_default();
    let gi = c
        .get("gi")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let gi_str = |k: &str| gi.get(k).map(js_text).unwrap_or_default();
    let states: Vec<String> = match edt.kid("extension") {
        Some(blk) => gi
            .keys()
            .filter(|k| k.starts_with("PS:"))
            .filter(|k| {
                let low = k[3..].to_lowercase();
                let want = gi_str(k)
                    .split("=>")
                    .nth(1)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Extended")
                    .to_string();
                blk.children.iter().any(|e| {
                    (e.local.to_lowercase() == low && e.text == want)
                        || (e.local.to_lowercase() == format!("{low}extension")
                            && e.kids_named("types")
                                .any(|t| t.kid_text("state") == Some("Extended")))
                })
            })
            .cloned()
            .collect(),
        None => vec![],
    };
    let contained: Vec<N> = edt
        .kids_named("containedObjects")
        .map(|co| {
            el(
                "xr:ContainedObject",
                vec![],
                vec![
                    text("xr:ClassId", co.attr("classId")),
                    text("xr:ObjectId", co.attr("objectId")),
                ],
                None,
            )
        })
        .collect();
    if types_list.is_empty() && this_node.is_none() && states.is_empty() && contained.is_empty() {
        let e = truthy(c.get("info").and_then(|i| i.get("empty")))
            || ctx_key.ends_with(ADOPTED)
            || edt.kid_text("objectBelonging") == Some("Adopted");
        return if e {
            vec![empty("InternalInfo")]
        } else {
            vec![]
        };
    }
    let gi_order = strs(c.get("giOrder"));
    let rank = |cat: &str| gi_order.iter().position(|g| g == cat).unwrap_or(1000);
    let edt_kind = c.get("edtKind").cloned().unwrap_or(Value::Null);
    enum Gt<'a> {
        T(&'a Element, String),
        Ps(String),
    }
    let mut gts: Vec<Gt> = types_list
        .iter()
        .map(|t| {
            Gt::T(
                t,
                edt_kind
                    .get(&t.local)
                    .map(js_text)
                    .unwrap_or_else(|| "undefined".into()),
            )
        })
        .collect();
    gts.extend(states.iter().map(|k| Gt::Ps(k.clone())));
    let key = |x: &Gt| match x {
        Gt::T(_, c) => rank(c),
        Gt::Ps(k) => rank(k),
    };
    gts.sort_by_key(|x| key(x));
    let mut out = contained;
    if let Some(t) = this_node {
        out.push(el("xr:ThisNode", vec![], vec![], Some(t.into())));
    }
    let owner = g(|g| g.object_owner.clone()).unwrap_or_default();
    for x in gts {
        match x {
            Gt::Ps(k) => {
                let st = gi_str(&k)
                    .split("=>")
                    .nth(1)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Extended")
                    .to_string();
                out.push(el(
                    "xr:PropertyState",
                    vec![],
                    vec![
                        text("xr:Property", Some(&k[3..])),
                        text("xr:State", Some(&st)),
                    ],
                    None,
                ));
            }
            Gt::T(t, cat) => {
                let gs = gi_str(&cat);
                if gs.is_empty() {
                    warn(
                        "guess",
                        "mdo-rev-generated-type",
                        &format!("{cat}: no learned name rule"),
                    );
                }
                let name = if let Some(r) = gs.strip_prefix('=') {
                    r.to_string()
                } else if let Some(r) = gs.strip_suffix("|^") {
                    let mut v = vec![owner.clone()];
                    v.extend(names.iter().cloned());
                    format!("{r}.{}", v.join("."))
                } else {
                    format!("{}.{}", &gs[..gs.len().saturating_sub(1)], names.join("."))
                };
                out.push(el(
                    "xr:GeneratedType",
                    vec![a("name", name), a("category", cat)],
                    vec![
                        text("xr:TypeId", t.attr("typeId")),
                        text("xr:ValueId", t.attr("valueTypeId")),
                    ],
                    None,
                ));
            }
        }
    }
    vec![el("InternalInfo", vec![], out, None)]
}

fn name_of(e: &Element) -> String {
    e.kid_text("name").unwrap_or("").to_string()
}

fn child_objects(
    ctx_key: &str,
    edt: &Element,
    names: &[String],
    obj_rel: &str,
    files: &mut Vec<(String, Vec<u8>)>,
) -> Vec<N> {
    let Some(c) = rev_get(ctx_key) else {
        return vec![];
    };
    let kind_feature: Vec<(String, String)> = c
        .get("co")
        .and_then(|v| v.as_object())
        .map(|m| {
            m.iter()
                .filter(|(k, _)| k.starts_with("kind:"))
                .map(|(k, f)| (k[5..].to_string(), js_text(f)))
                .collect()
        })
        .unwrap_or_default();
    let mut order = strs(c.get("childOrder"));
    for (k, _) in &kind_feature {
        if !order.contains(k) {
            order.push(k.clone());
        }
    }
    let mut out = Vec::new();
    for kind in order {
        let Some((_, f)) = kind_feature.iter().find(|(k, _)| *k == kind) else {
            continue;
        };
        for e in edt.children.iter().filter(|x| x.local == *f) {
            if kind == "Form" || kind == "Template" {
                out.push(el(
                    &kind,
                    vec![],
                    vec![],
                    Some(name_of(e)).filter(|s| !s.is_empty()),
                ));
                descriptor(&format!("{ctx_key}.{kind}"), &kind, e, obj_rel, files);
                continue;
            }
            if kind == "Recalculation" {
                out.push(el(
                    &kind,
                    vec![],
                    vec![],
                    Some(name_of(e)).filter(|s| !s.is_empty()),
                ));
                let mut nm = names.to_vec();
                nm.push(name_of(e));
                let node = object_node(&format!("{ctx_key}.{kind}"), &kind, e, &nm, obj_rel, files);
                let mut root = el("MetaDataObject", md_ns(), vec![node], None);
                files.push((
                    format!("{obj_rel}/Recalculations/{}.xml", name_of(e)),
                    serialize_xml(std::mem::take(&mut root)),
                ));
                continue;
            }
            if e.attr("uuid").is_none() {
                let t = if ctx_key == "ExternalDataSource" {
                    e.text[e.text.rfind('.').map(|i| i + 1).unwrap_or(0)..].to_string()
                } else {
                    e.text.clone()
                };
                out.push(el(&kind, vec![], vec![], Some(t).filter(|s| !s.is_empty())));
                continue;
            }
            let mut nm = names.to_vec();
            nm.push(name_of(e));
            out.push(object_node(
                &format!("{ctx_key}.{kind}"),
                &kind,
                e,
                &nm,
                obj_rel,
                files,
            ));
        }
    }
    out
}

// ---- borrowed objects of kinds never learned borrowed

const HEAD: [&str; 4] = [
    "ObjectBelonging",
    "Name",
    "Comment",
    "ExtendedConfigurationObject",
];
fn head_template(ctx_key: &str) -> Option<Value> {
    let top = !ctx_key.contains('.');
    let mut c: Vec<(String, Arc<Value>)> = rev_entries()
        .into_iter()
        .filter(|(k, v)| {
            k.ends_with(ADOPTED)
                && !k[..k.len() - ADOPTED.len()].contains('.') == top
                && HEAD.iter().all(|p| {
                    v.get("props")
                        .and_then(|ps| ps.get(*p))
                        .is_some_and(|x| truthy(Some(x)))
                })
        })
        .collect();
    c.sort_by(|a, b| num(b.1.get("n")).partial_cmp(&num(a.1.get("n"))).unwrap());
    c.into_iter().next().map(|x| (*x.1).clone())
}
fn head_prop(tpl: &Value, p: &str) -> Value {
    let mut v = tpl
        .get("props")
        .and_then(|ps| ps.get(p))
        .cloned()
        .unwrap_or(Value::Null);
    if p == "ExtendedConfigurationObject" {
        if let Some(o) = v.as_object_mut() {
            o.insert("def".into(), Value::Null);
            o.insert("defRare".into(), Value::Null);
        }
    }
    v
}
fn evidence_only(info: &Value) -> Value {
    let mut v = info.clone();
    if let Some(o) = v.as_object_mut() {
        o.insert(
            "ev".into(),
            serde_json::json!({"with": true, "without": false}),
        );
        o.insert("defRare".into(), Value::Null);
    }
    v
}
fn learned_states() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (k, c) in rev_entries() {
        if k.ends_with(ADOPTED) {
            for g in strs(c.get("giOrder")) {
                if g.starts_with("PS:") && !out.contains(&g) {
                    out.push(g);
                }
            }
        }
    }
    out
}
fn state_mapping(ctx_key: &str, ps: &str) -> String {
    let m = crate::to_edt::object::schema_get(ctx_key)
        .and_then(|c| c.get("ext"))
        .and_then(|e| e.get("state"))
        .and_then(|s| s.get(format!("#{}", &ps[3..])))
        .map(js_text);
    match m {
        Some(m) if m.contains("=>") && !m.starts_with('-') => m,
        _ => "Extended=>Extended".into(),
    }
}
fn complete_adopted(ctx_key: &str) {
    if !g(|g| g.completed.insert(ctx_key.into())) {
        return;
    }
    let Some(c) = rev_get(&format!("{ctx_key}{ADOPTED}")) else {
        return;
    };
    let Some(own) = rev_get(ctx_key) else { return };
    if c.get("xmlOrder").is_none() || own.get("xmlOrder").is_none() {
        return;
    }
    let tpl = head_template(ctx_key);
    let mut order = strs(c.get("xmlOrder"));
    let mut props = c
        .get("props")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    if let Some(tpl) = &tpl {
        for (hi, p) in HEAD.iter().enumerate() {
            if props.get(*p).is_some_and(|x| truthy(Some(x))) {
                continue;
            }
            props.insert((*p).into(), head_prop(tpl, p));
            let before = HEAD[..hi]
                .iter()
                .rev()
                .find(|q| order.iter().any(|o| o == **q));
            let at = before
                .map(|b| order.iter().position(|o| o == b).unwrap() + 1)
                .unwrap_or(0);
            order.insert(at, (*p).into());
        }
    }
    let own_order = strs(own.get("xmlOrder"));
    for (i, p) in own_order.iter().enumerate() {
        if props.get(p).is_some_and(|x| truthy(Some(x))) {
            continue;
        }
        props.insert(
            p.clone(),
            evidence_only(
                own.get("props")
                    .and_then(|ps| ps.get(p))
                    .unwrap_or(&Value::Null),
            ),
        );
        let prev = own_order[..i]
            .iter()
            .rev()
            .find(|q| order.contains(q))
            .cloned();
        let at = prev
            .map(|q| order.iter().position(|o| *o == q).unwrap() + 1)
            .unwrap_or(order.len());
        order.insert(at, p.clone());
    }
    let mut gi = c
        .get("gi")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let mut gi_order = strs(c.get("giOrder"));
    for k in learned_states() {
        if !gi.get(&k).is_some_and(|x| truthy(Some(x))) {
            gi.insert(k.clone(), Value::String(state_mapping(ctx_key, &k)));
            gi_order.push(k);
        }
    }
    let mut nc = c.as_object().cloned().unwrap_or_default();
    nc.insert("xmlOrder".into(), serde_json::json!(order));
    nc.insert("props".into(), Value::Object(props));
    nc.insert("gi".into(), Value::Object(gi));
    nc.insert("giOrder".into(), serde_json::json!(gi_order));
    rev_set(&format!("{ctx_key}{ADOPTED}"), Value::Object(nc));
}
fn adopted_from_own(ctx_key: &str) -> bool {
    let Some(own) = rev_get(ctx_key) else {
        return false;
    };
    if own.get("xmlOrder").is_none() {
        return false;
    }
    let Some(tpl) = head_template(ctx_key) else {
        return false;
    };
    let mut props = Map::new();
    for p in HEAD {
        props.insert(p.into(), head_prop(&tpl, p));
    }
    let own_order = strs(own.get("xmlOrder"));
    for p in &own_order {
        if !HEAD.contains(&p.as_str()) {
            props.insert(
                p.clone(),
                evidence_only(
                    own.get("props")
                        .and_then(|ps| ps.get(p))
                        .unwrap_or(&Value::Null),
                ),
            );
        }
    }
    let at = own_order
        .iter()
        .position(|p| p == "Comment")
        .map(|i| i as isize)
        .unwrap_or(-1);
    let mut cand = vec!["ObjectBelonging".to_string()];
    cand.extend(own_order[..((at + 1) as usize)].iter().cloned());
    cand.push("ExtendedConfigurationObject".into());
    cand.extend(own_order[((at + 1) as usize)..].iter().cloned());
    let mut xml_order: Vec<String> = Vec::new();
    for (i, p) in cand.iter().enumerate() {
        if props.get(p).is_some_and(|x| truthy(Some(x)))
            && cand.iter().position(|q| q == p) == Some(i)
        {
            xml_order.push(p.clone());
        }
    }
    let ps = learned_states();
    let mut gi = own
        .get("gi")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    for k in &ps {
        gi.insert(k.clone(), Value::String(state_mapping(ctx_key, k)));
    }
    let mut gi_order = strs(own.get("giOrder"));
    gi_order.extend(ps);
    let mut nc = own.as_object().cloned().unwrap_or_default();
    nc.insert("n".into(), serde_json::json!(0));
    nc.insert("xmlOrder".into(), serde_json::json!(xml_order));
    nc.insert("props".into(), Value::Object(props));
    nc.insert("gi".into(), Value::Object(gi));
    nc.insert("giOrder".into(), serde_json::json!(gi_order));
    let mut info = own
        .get("info")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    info.insert("empty".into(), serde_json::json!(1));
    nc.insert("info".into(), Value::Object(info));
    rev_set(&format!("{ctx_key}{ADOPTED}"), Value::Object(nc));
    true
}

fn adopted_key(ctx_key: &str, e: &Element) -> String {
    if e.kid_text("objectBelonging") != Some("Adopted") {
        return ctx_key.into();
    }
    let ak = format!("{ctx_key}{ADOPTED}");
    if rev_has(&ak) {
        complete_adopted(ctx_key);
        return ak;
    }
    let kind = &ctx_key[ctx_key.rfind('.').unwrap_or(0)..];
    let depth = ctx_key.split('.').count();
    let near = if ctx_key.contains('.') {
        let mut c: Vec<(String, f64)> = rev_entries()
            .into_iter()
            .filter(|(k, _)| {
                k.ends_with(&format!("{kind}{ADOPTED}")) && k.split('.').count() == depth
            })
            .map(|(k, v)| (k, num(v.get("n"))))
            .collect();
        c.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        c.into_iter().next().map(|x| x.0)
    } else {
        None
    };
    if let Some(near) = near {
        warn(
            "guess",
            "mdo-rev-sibling-adopted",
            &format!(
                "{ctx_key}: borrowed object written as in {}",
                &near[..near.len() - ADOPTED.len()]
            ),
        );
        let s = rev_get(&near).unwrap();
        let own = rev_get(ctx_key);
        let nv = match own
            .as_ref()
            .and_then(|o| o.get("gi"))
            .and_then(|v| v.as_object())
        {
            Some(own_gi) => {
                let ps: Vec<String> = strs(s.get("giOrder"))
                    .into_iter()
                    .filter(|g| g.starts_with("PS:"))
                    .collect();
                let mut gi = own_gi.clone();
                for p in &ps {
                    gi.insert(
                        p.clone(),
                        s.get("gi")
                            .and_then(|m| m.get(p))
                            .cloned()
                            .unwrap_or(Value::Null),
                    );
                }
                let mut go = strs(own.as_ref().unwrap().get("giOrder"));
                go.extend(ps);
                let mut nc = s.as_object().cloned().unwrap_or_default();
                nc.insert("gi".into(), Value::Object(gi));
                nc.insert("giOrder".into(), serde_json::json!(go));
                nc.insert(
                    "edtKind".into(),
                    own.as_ref()
                        .unwrap()
                        .get("edtKind")
                        .filter(|v| !v.is_null())
                        .cloned()
                        .or_else(|| s.get("edtKind").cloned())
                        .unwrap_or(Value::Null),
                );
                Value::Object(nc)
            }
            None => (*s).clone(),
        };
        rev_set(&ak, nv);
        complete_adopted(ctx_key);
        return ak;
    }
    if adopted_from_own(ctx_key) {
        warn("guess", "mdo-rev-unseen-adopted", &format!("{ctx_key}: no borrowed object of this kind learned, written by the rule of borrowed objects"));
        return ak;
    }
    warn(
        "guess",
        "mdo-rev-unseen-adopted",
        &format!("{ctx_key}: no borrowed object of this kind learned, written as an own one"),
    );
    ctx_key.into()
}

fn object_node(
    ctx_key: &str,
    kind: &str,
    e: &Element,
    names: &[String],
    obj_rel: &str,
    files: &mut Vec<(String, Vec<u8>)>,
) -> N {
    let k = adopted_key(ctx_key, e);
    let c = rev_get(&k).unwrap_or_else(|| Arc::new(Value::Null));
    let (_, rn) = record_nodes(&k, e);
    let mut inner = internal_info(&k, e, names, None);
    inner.push(el("Properties", vec![], rn, None));
    let co = child_objects(ctx_key, e, names, obj_rel, files);
    push_children(&mut inner, co, &c);
    el(
        kind,
        vec![a("uuid", e.attr("uuid").unwrap_or("undefined"))],
        inner,
        None,
    )
}
fn push_children(inner: &mut Vec<N>, co: Vec<N>, c: &Value) {
    if !co.is_empty() {
        inner.push(el("ChildObjects", vec![], co, None));
    } else if let Some(cc) = c.get("co") {
        // learned empty at least as often as absent; or never seen empty but a kind with children (a borrowed
        // register without own dimensions): the Configurator writes `<ChildObjects/>` there too
        let has_kinds = cc.as_object().is_some_and(|o| o.keys().any(|k| k.starts_with("kind:")));
        let seen_empty = truthy(cc.get("empty")) && num(cc.get("empty")) >= num(cc.get("none"));
        if seen_empty || (has_kinds && num(cc.get("none")) == 0.0) {
            inner.push(empty("ChildObjects"));
        }
    }
}

fn help(edt: &Element) -> Option<N> {
    let h = edt.kid("help")?;
    Some(el(
        "Help",
        vec![ext_ns(), xs(), xsi_ns(), a("version", "2.20")],
        h.kids_named("pages")
            .map(|p| text("Page", Some(p.kid_text("lang").unwrap_or(""))))
            .collect(),
        None,
    ))
}

fn descriptor(
    ctx_key: &str,
    kind: &str,
    e: &Element,
    obj_rel: &str,
    files: &mut Vec<(String, Vec<u8>)>,
) {
    let nm = name_of(e);
    let k = adopted_key(ctx_key, e);
    let (_, rn) = record_nodes(&k, e);
    let mut inner = if k.ends_with(ADOPTED) {
        internal_info(&k, e, std::slice::from_ref(&nm), None)
    } else {
        vec![]
    };
    inner.push(el("Properties", vec![], rn, None));
    let node = el(
        kind,
        vec![a("uuid", e.attr("uuid").unwrap_or("undefined"))],
        inner,
        None,
    );
    files.push((
        format!("{obj_rel}/{kind}s/{nm}.xml"),
        serialize_xml(el("MetaDataObject", md_ns(), vec![node], None)),
    ));
    if let Some(h) = help(e) {
        files.push((
            format!("{obj_rel}/{kind}s/{nm}/Ext/Help.xml"),
            serialize_xml(h),
        ));
    }
}

fn predefined(cls: &str, edt: &Element) -> Option<N> {
    let pe = edt.kid("predefined")?;
    let ctx_key = format!("{cls}.Predefined");
    let borrowed = edt.kid_text("objectBelonging") == Some("Adopted");
    let c = rev_get(&ctx_key);
    fn item(
        e: &Element,
        cls: &str,
        edt: &Element,
        ctx_key: &str,
        c: &Option<Arc<Value>>,
        borrowed: bool,
    ) -> N {
        let mut nodes = Vec::new();
        let order = c
            .as_ref()
            .map(|c| strs(c.get("xmlOrder")))
            .unwrap_or_default();
        for p in &order {
            let info = c
                .as_ref()
                .and_then(|c| c.get("props"))
                .and_then(|ps| ps.get(p))
                .cloned()
                .unwrap_or(Value::Null);
            if p == "ChildItems" || p == "ExtensionState" {
                continue;
            }
            if cls == "ChartOfAccounts" && (p == "AccountingFlags" || p == "ExtDimensionTypes") {
                if p == "ExtDimensionTypes"
                    && edt
                        .kid_text("maxExtDimensionCount")
                        .and_then(|s| s.parse::<f64>().ok())
                        .unwrap_or(0.0)
                        == 0.0
                {
                    continue;
                }
                nodes.push(accounts_node(p, e, edt));
                continue;
            }
            let f = feature_for(ctx_key, p);
            let es: Vec<&Element> = e.children.iter().filter(|x| x.local == f).collect();
            if es.is_empty() {
                if let Some(d) = info.get("def").filter(|d| truthy(Some(d))) {
                    if !absent_here(&info) {
                        nodes.push(from_template(d));
                    }
                }
                continue;
            }
            if p == "Code" && es[0].attr("type").is_some() {
                let v = es[0].kid_text("value").unwrap_or("");
                let numv = es[0].attr("type") == Some("core:NumberValue");
                nodes.push(el(
                    "Code",
                    if numv {
                        vec![a("xsi:type", "xs:decimal")]
                    } else {
                        vec![]
                    },
                    vec![],
                    Some(v).filter(|s| !s.is_empty()).map(String::from),
                ));
                continue;
            }
            nodes.extend(prop_nodes(ctx_key, p, &info, &es));
        }
        if borrowed {
            nodes.push(text(
                "ExtensionState",
                Some(
                    e.kid("extension")
                        .and_then(|x| x.kid_text("state"))
                        .unwrap_or("Native"),
                ),
            ));
        }
        let nested = if cls == "ChartOfAccounts" {
            "childItems"
        } else {
            "content"
        };
        let chn: Vec<N> = e
            .kids_named(nested)
            .map(|x| item(x, cls, edt, ctx_key, c, borrowed))
            .collect();
        if !chn.is_empty() {
            nodes.push(el("ChildItems", vec![], chn, None));
        }
        el(
            "Item",
            vec![a("id", e.attr("id").unwrap_or("undefined"))],
            nodes,
            None,
        )
    }
    g(|g| g.predef_mode = true);
    let items: Vec<N> = pe
        .kids_named("items")
        .map(|x| item(x, cls, edt, &ctx_key, &c, borrowed))
        .collect();
    g(|g| g.predef_mode = false);
    let t = match cls {
        "ChartOfCharacteristicTypes" => "PlanOfCharacteristicKindPredefinedItems".to_string(),
        "ChartOfCalculationTypes" => "CalculationTypePredefinedItems".into(),
        _ => format!("{cls}PredefinedItems"),
    };
    Some(el(
        "PredefinedData",
        vec![
            a("xmlns", "http://v8.1c.ru/8.3/xcf/predef"),
            a("xmlns:v8", "http://v8.1c.ru/8.1/data/core"),
            xr(),
            xs(),
            xsi_ns(),
            a("xsi:type", t),
            a("version", "2.20"),
        ],
        items,
        None,
    ))
}

fn accounts_node(p: &str, e: &Element, edt: &Element) -> N {
    let chart = format!("ChartOfAccounts.{}", g(|g| g.object_name.clone()));
    let flags = |item: &Element, list: &str, kind: &str| -> Vec<N> {
        let feat = if kind == "AccountingFlag" {
            "accountingFlags"
        } else {
            "extDimensionAccountingFlags"
        };
        let set: HashSet<String> = item.kids_named(feat).map(|x| x.text.clone()).collect();
        edt.kids_named(list)
            .map(|f| {
                let r = format!("{chart}.{kind}.{}", name_of(f));
                let v = if set.contains(&r) { "true" } else { "false" };
                el("Flag", vec![a("ref", r)], vec![], Some(v.into()))
            })
            .collect()
    };
    if p == "AccountingFlags" {
        let fl = flags(e, "accountingFlags", "AccountingFlag");
        return if fl.is_empty() {
            empty("AccountingFlags")
        } else {
            el("AccountingFlags", vec![], fl, None)
        };
    }
    let ets: Vec<&Element> = e.kids_named("extDimensionTypes").collect();
    if ets.is_empty() {
        return empty("ExtDimensionTypes");
    }
    el(
        "ExtDimensionTypes",
        vec![],
        ets.iter()
            .map(|x| {
                let fl = flags(
                    x,
                    "extDimensionAccountingFlags",
                    "ExtDimensionAccountingFlag",
                );
                el(
                    "ExtDimensionType",
                    vec![a("name", x.kid_text("characteristicType").unwrap_or(""))],
                    vec![
                        text("Turnover", Some(x.kid_text("turnover").unwrap_or("false"))),
                        if fl.is_empty() {
                            empty("AccountingFlags")
                        } else {
                            el("AccountingFlags", vec![], fl, None)
                        },
                    ],
                    None,
                )
            })
            .collect(),
        None,
    )
}

fn content(edt: &Element) -> Option<N> {
    let cs: Vec<&Element> = edt.kids_named("content").collect();
    // the platform writes Content.xml of every own exchange plan, an empty one too (20 of 20 in УТ 11);
    // EDT keeps nothing for an empty content
    if cs.is_empty() && edt.kid_text("objectBelonging") == Some("Adopted") {
        return None;
    }
    Some(el(
        "ExchangePlanContent",
        vec![ext_ns(), xr(), xs(), xsi_ns(), a("version", "2.20")],
        cs.iter()
            .map(|c| {
                el(
                    "Item",
                    vec![],
                    vec![
                        text("Metadata", Some(c.kid_text("mdObject").unwrap_or(""))),
                        text(
                            "AutoRecord",
                            Some(c.kid_text("autoRecord").unwrap_or("Deny")),
                        ),
                    ],
                    None,
                )
            })
            .collect(),
        None,
    ))
}

fn aggregates(edt: &Element, name: &str) -> Option<N> {
    let ag = edt.kid("aggregates")?;
    let dims: Vec<String> = edt.kids_named("dimensions").map(name_of).collect();
    Some(el(
        "AccumulationRegisterAggregates",
        vec![
            ext_ns(),
            a("xmlns:v8", "http://v8.1c.ru/8.1/data/core"),
            xr(),
            xs(),
            xsi_ns(),
            a("version", "2.20"),
        ],
        ag.kids_named("aggregates")
            .map(|gg| {
                let used: HashSet<String> = gg
                    .kids_named("dimensions")
                    .map(|d| d.text.clone())
                    .collect();
                el(
                    "Aggregate",
                    vec![a("id", gg.attr("id").unwrap_or("undefined"))],
                    vec![
                        text("Use", Some(gg.kid_text("use").unwrap_or("Auto"))),
                        text(
                            "Periodicity",
                            Some(gg.kid_text("periodicity").unwrap_or("Auto")),
                        ),
                        el(
                            "Dimensions",
                            vec![],
                            dims.iter()
                                .map(|d| {
                                    let r = format!("AccumulationRegister.{name}.Dimension.{d}");
                                    let v = if used.contains(&r) { "true" } else { "false" };
                                    el("Dimension", vec![a("ref", r)], vec![], Some(v.into()))
                                })
                                .collect(),
                            None,
                        ),
                    ],
                    None,
                )
            })
            .collect(),
        None,
    ))
}

fn picture(src: &Path, rel: &str, edt: &Element) -> Option<N> {
    let dir = crate::common::fs::rel_path(src, rel)
        .parent()?
        .to_path_buf();
    let re = crate::re!(r"^Picture\.\w+$");
    let f = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| re.is_match(n))
        .min_by(|a, b| a.cmp(b))?;
    let tp = edt.kid("transparentPixel");
    let mut nodes = vec![
        text("xr:Abs", Some(&f)),
        text(
            "xr:LoadTransparent",
            Some(if tp.is_some() { "true" } else { "false" }),
        ),
    ];
    if let Some(tp) = tp {
        nodes.push(el(
            "xr:TransparentPixel",
            vec![
                a("x", tp.kid_text("x").unwrap_or("0")),
                a("y", tp.kid_text("y").unwrap_or("0")),
            ],
            vec![],
            None,
        ));
    }
    Some(el(
        "ExtPicture",
        vec![ext_ns(), xr(), xs(), xsi_ns(), a("version", "2.20")],
        vec![el("Picture", vec![], nodes, None)],
        None,
    ))
}

/// Converter entry: (src, rel of the .mdo) -> [(dump path, bytes)].
pub fn mdo_to_xml(src: &Path, rel: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let edt = parse::parse(&String::from_utf8_lossy(&std::fs::read(
        crate::common::fs::rel_path(src, rel),
    )?))?;
    let cls = edt.local.clone();
    let parts: Vec<&str> = rel.split('/').collect();
    let fmt = project_format(src);
    g(|g| {
        g.object_name = edt.kid_text("name").unwrap_or("").into();
        g.object_owner = if parts.len() > 4 {
            Some(parts[1].into())
        } else {
            None
        };
        g.src_root = src.to_path_buf();
        g.target_fmt = fmt;
    });
    let name = name_of(&edt);
    let mut op: Vec<&str> = parts[..parts.len() - 2].to_vec();
    op.push(&name);
    let obj_rel = op.join("/");
    let mut files = Vec::new();
    let this_node = edt.attr("thisNode");
    let k = adopted_key(&cls, &edt);
    let (_, rn) = record_nodes(&k, &edt);
    let mut inner = internal_info(&k, &edt, std::slice::from_ref(&name), this_node);
    inner.push(el("Properties", vec![], rn, None));
    let co = child_objects(
        &cls,
        &edt,
        std::slice::from_ref(&name),
        &obj_rel,
        &mut files,
    );
    let c = rev_get(&k).unwrap_or_else(|| Arc::new(Value::Null));
    push_children(&mut inner, co, &c);
    let body = el(
        &cls,
        vec![a("uuid", edt.attr("uuid").unwrap_or("undefined"))],
        inner,
        None,
    );
    files.insert(
        0,
        (
            format!("{obj_rel}.xml"),
            serialize_xml(el("MetaDataObject", md_ns(), vec![body], None)),
        ),
    );
    if let Some(h) = help(&edt) {
        files.push((format!("{obj_rel}/Ext/Help.xml"), serialize_xml(h)));
    }
    if matches!(
        cls.as_str(),
        "Catalog" | "ChartOfAccounts" | "ChartOfCharacteristicTypes" | "ChartOfCalculationTypes"
    ) {
        if let Some(p) = predefined(&cls, &edt) {
            files.push((format!("{obj_rel}/Ext/Predefined.xml"), serialize_xml(p)));
        }
    }
    if cls == "ExchangePlan" {
        if let Some(x) = content(&edt) {
            files.push((format!("{obj_rel}/Ext/Content.xml"), serialize_xml(x)));
        }
    }
    if cls == "AccumulationRegister" {
        if let Some(x) = aggregates(&edt, &name) {
            files.push((format!("{obj_rel}/Ext/Aggregates.xml"), serialize_xml(x)));
        }
    }
    if cls == "CommonPicture" {
        if let Some(x) = picture(src, rel, &edt) {
            files.push((format!("{obj_rel}/Ext/Picture.xml"), serialize_xml(x)));
        }
    }
    Ok(files)
}

/// The XML version the project is converted to (2.20, 2.21).
pub fn target_format() -> String {
    g(|g| g.target_fmt.clone())
}
/// The project's script variant is Russian (Configuration.mdo; a project without it is taken as Russian, as the
/// platform's default): there the form's own command bar without a name is FormCommandBar in EDT.
pub fn script_russian() -> bool {
    thread_local! {
        static CACHE: RefCell<HashMap<std::path::PathBuf, bool>> = RefCell::new(HashMap::new());
    }
    let root = g(|g| g.src_root.clone());
    CACHE.with(|c| {
        *c.borrow_mut().entry(root.clone()).or_insert_with(|| {
            std::fs::read_to_string(root.join("Configuration").join("Configuration.mdo"))
                .map(|t| !t.contains("<scriptVariant>English</scriptVariant>"))
                .unwrap_or(true)
        })
    })
}
pub fn set_target_fmt(src: &Path) {
    let f = project_format(src);
    g(|g| {
        g.target_fmt = f;
        g.src_root = src.to_path_buf();
    });
}
pub fn keys_debug() -> usize {
    rev_keys().len()
}
