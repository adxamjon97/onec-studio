//! Port of tools/edt-xml/form.mjs (+ form-names, form-types, form-dcs, form-files, modes):
//! managed form Ext/Form.xml -> Form.form, driven by the learned form schema.
//! Not ported yet: charts, planners, graphical schemes (their own files) and --base-dump of borrowed forms.
use crate::common::fs::read_file;
use crate::common::shape::{lc, shape_of, Shape};
use crate::common::warn::warn;
use crate::to_edt::object::{color_def, convert_type, typed_value, State};
use crate::tree::parse::{self, Element};
use crate::tree::write::{a, ch, el, empty, serialize_edt, tx, N};
use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

// ---------------------------------------------------------------- schema and modes

fn load(gz: &[u8]) -> Value {
    let mut s = String::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_string(&mut s)
        .expect("form schema");
    serde_json::from_str(&s).expect("form schema json")
}
static FORM: LazyLock<Value> =
    LazyLock::new(|| load(include_bytes!("../../data/schema-form.json.gz")));
static FORM_EXT: LazyLock<Value> =
    LazyLock::new(|| load(include_bytes!("../../data/schema-form-ext.json.gz")));
static FORM_OBJ: LazyLock<Value> =
    LazyLock::new(|| load(include_bytes!("../../data/schema-form-obj.json.gz")));

static MODE_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+\.\d+/\d+\.\d+\.\d+$").unwrap());

fn learned_modes(v: &Value, out: &mut HashSet<i64>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if MODE_KEY.is_match(k) {
                    out.insert(mode_key_num(k));
                }
                learned_modes(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                learned_modes(x, out);
            }
        }
        _ => {}
    }
}

pub fn compat_num(v: &str) -> i64 {
    let p: Vec<i64> = v.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    p.first().copied().unwrap_or(0) * 1_000_000
        + p.get(1).copied().unwrap_or(0) * 1000
        + p.get(2).copied().unwrap_or(0)
}
pub fn format_for(compat: i64) -> &'static str {
    if compat >= 8_005_000 {
        "2.21"
    } else {
        "2.20"
    }
}
fn format_num(f: &str) -> i64 {
    let p: Vec<i64> = f.split('.').map(|x| x.parse().unwrap_or(0)).collect();
    p.first().copied().unwrap_or(0) * 100 + p.get(1).copied().unwrap_or(0)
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
pub fn project_mode_num(format: Option<&str>, compat: i64) -> i64 {
    format_num(format.unwrap_or(format_for(compat))) * 100_000_000 + compat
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
static FORMAT_OF_XML: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\x{feff}?\s*(?:<\?xml[^>]*\?>\s*)?<[^>]*?\sversion="(\d+\.\d+)""#).unwrap()
});
pub fn format_of_xml(text: &str) -> Option<String> {
    FORMAT_OF_XML.captures(text).map(|c| c[1].to_string())
}

pub fn external_dump_mode(root: &Path) -> Option<(Option<String>, i64)> {
    let mut names: Vec<String> = std::fs::read_dir(root)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".xml"))
        .collect();
    names.sort();
    if names.iter().any(|n| n == "Configuration.xml") {
        return None;
    }
    let re = crate::re!(r"<MetaDataObject\b[^>]*>\s*<External(?:DataProcessor|Report)\b");
    for f in names {
        let t = String::from_utf8_lossy(&std::fs::read(root.join(&f)).ok()?)
            .chars()
            .take(2048)
            .collect::<String>();
        if !re.is_match(&t) {
            continue;
        }
        let format = format_of_xml(&t);
        let c = if format.as_deref().is_some_and(|f| f >= "2.21") {
            8_005_001
        } else {
            8_003_027
        };
        return Some((format, c));
    }
    None
}

/// 2.20/8.3.16: the mode of the УТ 11 EDT sample (see the UsualGroup Behavior rule in node).
const USUAL_AS_AUTO_MODE: i64 = 220 * 100_000_000 + 8_003_016;

struct Ctx {
    schema: &'static Map<String, Value>,
    mode: i64,
    attr_types: HashMap<String, String>,
}
thread_local! {
    static UNLEARNED: RefCell<HashSet<i64>> = RefCell::new(HashSet::new());
    static MODES: RefCell<HashMap<usize, HashSet<i64>>> = RefCell::new(HashMap::new());
}

// ---------------------------------------------------------------- names and types (form-names.mjs, form-types.mjs)

/// formProps: attributes other than name/id/version as properties, then children, then the title's `formatted`.
fn form_props(x: &Element) -> Vec<Element> {
    let mut out: Vec<Element> = x
        .attrs
        .iter()
        .filter(|a| {
            !a.name.contains(':')
                && a.name != "xmlns"
                && !["name", "id", "version"].contains(&a.local.as_str())
        })
        .map(|a| Element {
            name: a.local.clone(),
            local: a.local.clone(),
            text: a.value.clone(),
            nsmap: x.nsmap.clone(),
            ..Default::default()
        })
        .collect();
    out.extend(x.children.iter().cloned());
    if let Some(fm) = x.kid("Title").and_then(|t| t.attr("formatted")) {
        out.push(Element {
            name: "Formatted".into(),
            local: "Formatted".into(),
            text: fm.into(),
            nsmap: x.nsmap.clone(),
            ..Default::default()
        });
    }
    out
}

/// (XML name, EDT name) of properties.
type Renames = Vec<(&'static str, &'static str)>;

static BY_CONTEXT: LazyLock<Vec<(Regex, Renames)>> =
    LazyLock::new(|| {
        vec![
            (
                crate::re!(r"^(Attribute|Parameter)(\.Column)?$").clone(),
                vec![("Type", "valueType")],
            ),
            (
                crate::re!(r"\.Settings\[DynamicList\]$").clone(),
                vec![("ManualQuery", "customQuery")],
            ),
            (
                crate::re!(r"^Attribute$").clone(),
                vec![
                    ("MainAttribute", "main"),
                    ("UseAlways", "notDefaultUseAlwaysAttributes"),
                    ("Save", "settingsSavedData"),
                ],
            ),
            (
                crate::re!(r"^CommandBar$").clone(),
                vec![("HorizontalLocation", "horizontalAlign")],
            ),
            (
                crate::re!(r"^Command$").clone(),
                vec![("ModifiesSavedData", "modifiesStoredData")],
            ),
            (
                crate::re!(r"^Attribute(\.Column)?$").clone(),
                vec![("FillCheck", "fillChecking")],
            ),
            (crate::re!(r"^(Form$)").clone(), vec![]), // placeholder: the negative lookahead below is coded by hand
            (
                crate::re!(r"^RadioButtonField$").clone(),
                vec![("RadioButtonType", "radioButtonsType")],
            ),
            (
                crate::re!(r"^(LabelField|.*Field)$").clone(),
                vec![("Hiperlink", "hyperlink")],
            ),
            (
                crate::re!(r"^Form$").clone(),
                vec![
                    ("Customizable", "allowFormCustomize"),
                    ("DetailsData", "detailsInformation"),
                    ("AutoShowState", "showState"),
                    ("CustomSettingsFolder", "userSettingsGroup"),
                    ("ReportFormType", "settingsForm"),
                    ("VariantAppearance", "currentVariantPresentationField"),
                ],
            ),
        ]
    });
fn form_feature(ctx_key: &str, local: &str) -> String {
    for (i, (re, map)) in BY_CONTEXT.iter().enumerate() {
        if i == 6 {
            // /^(?!Form$)/
            if ctx_key != "Form" {
                if let Some(f) = match local {
                    "ChildItemsWidth" => Some("slaveItemsWidth"),
                    "EqualColumnsWidth" | "EqualItemsWidth" => Some("equalElementsWidth"),
                    _ => None,
                } {
                    return f.into();
                }
            }
            continue;
        }
        if re.is_match(ctx_key) {
            if let Some((_, f)) = map.iter().find(|(l, _)| *l == local) {
                return f.to_string();
            }
        }
    }
    lc(local)
}

fn type_root(t: Option<&Element>) -> String {
    let types: Vec<&Element> = t
        .map(|t| {
            t.children
                .iter()
                .filter(|c| c.local == "Type" || c.local == "TypeSet")
                .collect()
        })
        .unwrap_or_default();
    if types.len() > 1 {
        return "Composite".into();
    }
    match types.first() {
        Some(t) => {
            let s = strip_prefix_word(&t.text);
            s.split('.').next().unwrap_or("").to_string()
        }
        None => "-".into(),
    }
}
fn strip_prefix_word(s: &str) -> &str {
    match s.find(':') {
        Some(i)
            if i > 0
                && s[..i]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_') =>
        {
            &s[i + 1..]
        }
        _ => s,
    }
}
fn attribute_types(form: &Element) -> HashMap<String, String> {
    let mut out = HashMap::new();
    if let Some(attrs) = form.kid("Attributes") {
        for a in &attrs.children {
            let n = a.attr("name").unwrap_or("undefined");
            out.insert(n.to_string(), type_root(a.kid("Type")));
            if let Some(cols) = a.kid("Columns") {
                for c in &cols.children {
                    out.insert(
                        format!("{n}.{}", c.attr("name").unwrap_or("undefined")),
                        type_root(c.kid("Type")),
                    );
                }
            }
        }
    }
    out
}
fn type_key_of(x: &Element, types: &HashMap<String, String>) -> String {
    if let Some(own) = x.kid("Type") {
        if !own.children.is_empty() {
            return type_root(Some(own));
        }
    }
    let Some(dp) = x.kid_text("DataPath") else {
        return "-".into();
    };
    if let Some(t) = types.get(dp) {
        return t.clone();
    }
    match types.get(dp.split('.').next().unwrap_or("")) {
        Some(r) => format!("{r}.*"),
        None => "-".into(),
    }
}

// ---------------------------------------------------------------- values

fn local(f: &str, x: &Element) -> Vec<N> {
    let mut m: Vec<(String, String)> = Vec::new();
    for i in &x.children {
        let k = i.kid_text("lang").unwrap_or("").to_string();
        let v = i.kid_text("content").unwrap_or("").to_string();
        match m.iter_mut().find(|(kk, _)| *kk == k) {
            Some(e) => e.1 = v,
            None => m.push((k, v)),
        }
    }
    m.into_iter()
        .map(|(k, v)| ch(f, vec![tx("key", k), tx("value", v)]))
        .collect()
}

fn adjustable(f: &str, p: &Element) -> N {
    let mut inner = Vec::new();
    if p.kid_text("Common") == Some("true") {
        inner.push(tx("common", "true"));
    }
    for r in p.kids_named("Value") {
        let name = r.attr("name").unwrap_or("");
        if name.is_empty() {
            warn(
                "loss",
                "form-role-without-name",
                &format!("{f}: EDT drops a value for a role without a name"),
            );
            continue;
        }
        let mut v = if r.text == "true" {
            vec![tx("value", "true")]
        } else {
            vec![]
        };
        v.push(tx("role", name));
        inner.push(ch("for", v));
    }
    ch(f, inner)
}

fn enum_case(t: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]+[A-Z][A-Za-z]*$").unwrap());
    if RE.is_match(t) {
        let mut c = t.chars();
        c.next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default()
    } else {
        t.into()
    }
}
fn data_path(t: &str) -> String {
    if t.contains('~') {
        warn(
            "loss",
            "form-unresolved-path",
            "EDT drops the ~ mark of an unresolved data path",
        );
    }
    t.strip_prefix('~')
        .unwrap_or(t)
        .split('~')
        .next()
        .unwrap_or("")
        .to_string()
}
fn dp_node(f: &str, t: &str) -> N {
    el(
        f,
        vec![a("xsi:type", "form:DataPath")],
        vec![tx("segments", data_path(t))],
        None,
    )
}
fn xsi(t: &str) -> Vec<(String, String)> {
    vec![a("xsi:type", t)]
}
fn plain_action(p: &Element) -> bool {
    p.local == "Action" && p.children.is_empty()
}
fn tv(f: &str, x: &Element) -> Option<N> {
    typed_value(f, x, &mut State::default())
}

const DCSSCH: &str = "http://v8.1c.ru/8.1/data-composition-system/schema";
fn is_dcs_record(p: &Element) -> bool {
    !p.children.is_empty()
        && p.children
            .iter()
            .all(|c| c.name.starts_with("dcssch:") || c.ns == DCSSCH)
}

static RE_DATAPATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"DataPath$").unwrap());
static RE_OLD_ALIGN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Titles(Left|Right)Data(\w+)$").unwrap());
static RE_TYPED_PROP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Value$|^(AssociatedTableElementId|Parameter)$").unwrap());

fn value(f: &str, p: &Element, parent: &Element, calls: Option<&[&Element]>) -> Vec<N> {
    let nch = p.children.is_empty();
    if !nch && p.kid("Common").is_some() {
        return vec![adjustable(f, p)];
    }
    if p.local == "AdditionSource" {
        return vec![tx("source", p.kid_text("Item").unwrap_or(""))];
    }
    if p.local == "Action" && nch {
        if p.attr("callType").is_some() {
            let one = [p];
            let list: &[&Element] = calls.unwrap_or(&one);
            let hs = list
                .iter()
                .map(|q| {
                    let c = q.attr("callType").unwrap_or("undefined");
                    let mut v = vec![tx("name", q.text.clone())];
                    if c != "Before" {
                        v.push(tx("callType", c));
                    }
                    ch("handlers", v)
                })
                .collect();
            return vec![el(
                f,
                xsi("form:FormExtensionCommandHandlerContainer"),
                hs,
                None,
            )];
        }
        return vec![el(
            f,
            xsi("form:FormCommandHandlerContainer"),
            vec![ch("handler", vec![tx("name", p.text.clone())])],
            None,
        )];
    }
    if RE_DATAPATH.is_match(&p.local) && nch {
        return vec![dp_node(f, &p.text)];
    }
    if is_dcs_record(p) {
        if p.nsmap.contains_key("dcssch") && !parent.nsmap.contains_key("dcssch") {
            warn(
                "loss",
                "form-dcs-local-namespace",
                &format!(
                    "{}: EDT drops a schema record declaring its own namespace",
                    p.kid_text("dataPath").unwrap_or(&p.local)
                ),
            );
            return vec![];
        }
        return vec![dcs_item(p)];
    }
    let pt = p.attr("type");
    if nch && !p.text.is_empty() && p.text.trim().is_empty() && pt.is_none() {
        return vec![];
    }
    if p.attr("nil") == Some("true") {
        return vec![el(f, xsi("core:UndefinedValue"), vec![], None)];
    }
    if p.local == "Border" && p.attr("width").is_some() {
        let b = border_def(p);
        return vec![el(f, b.attrs, b.children, None)];
    }
    if p.local == "Border" && p.attr("ref").unwrap_or("").starts_with("style:") {
        return vec![el(
            f,
            xsi("core:BorderRef"),
            vec![tx(
                "border",
                format!("Style.{}", &p.attr("ref").unwrap()[6..]),
            )],
            None,
        )];
    }
    if p.local.ends_with("Picture") && p.kid("Abs").is_some() {
        let tp = p.kid("TransparentPixel");
        let c = tp
            .map(|tp| {
                vec![ch(
                    "transparentPixel",
                    ["x", "y"]
                        .iter()
                        .filter_map(|n| {
                            tp.attr(n)
                                .filter(|v| !v.is_empty() && *v != "0")
                                .map(|v| tx(*n, v))
                        })
                        .collect(),
                )]
            })
            .unwrap_or_default();
        return vec![el(f, xsi("form:FormPicture"), c, None)];
    }
    if p.local == "MobileDeviceCommandBarContent" {
        return p
            .kids_named("Item")
            .map(|i| {
                let v = i.kid("Value");
                ch(
                    f,
                    vec![v.and_then(|v| tv("value", v)).unwrap_or_else(|| {
                        tx("value", v.map(|v| v.text.clone()).unwrap_or_default())
                    })],
                )
            })
            .collect();
    }
    if p.local.ends_with("Picture") {
        if let Some(r) = p.kid("Ref") {
            return vec![el(
                f,
                xsi("core:PictureRef"),
                vec![tx("picture", r.text.clone())],
                None,
            )];
        }
    }
    if p.local == "ChoiceList" {
        return p.kids_named("Item").map(choice_item).collect();
    }
    if p.local == "Scale" && !p.text.is_empty() && p.text.bytes().all(|c| c.is_ascii_digit()) {
        return vec![tx(f, format!("{}.0", p.text))];
    }
    if p.local == "Type" && (nch || p.children.iter().all(|c| c.local == "TypeId")) {
        return vec![empty(f)];
    }
    if pt == Some("xr:MDObjectRef") && nch {
        return vec![el(
            f,
            xsi("core:ReferenceValue"),
            vec![tx("value", p.text.clone())],
            None,
        )];
    }
    if pt.is_some() && nch && RE_TYPED_PROP.is_match(&p.local) {
        if let Some(t) = tv(f, p) {
            return vec![t];
        }
    }
    if p.local == "Parameter" && pt == Some("v8:TypeDescription") {
        return tv(f, p).into_iter().collect();
    }
    if p.local == "TypeLink" {
        return vec![type_link(f, p)];
    }
    if p.local == "ChoiceParameters" {
        return p.children.iter().map(choice_parameter).collect();
    }
    if p.local == "ChoiceParameterLinks" {
        return p.children.iter().map(choice_link).collect();
    }
    if p.local == "ChildrenAlign" {
        if let Some(c) = RE_OLD_ALIGN.captures(&p.text) {
            return vec![tx(f, format!("Items{}Titles{}", &c[2], &c[1]))];
        }
    }
    if p.local == "HeightControlVariant" {
        let m = match p.text.as_str() {
            "UseContentHeight" => Some("ByContent"),
            "UseHeightInFormRows" => Some("InFormRows"),
            "UseHeightInTableRows" => Some("InTableRows"),
            _ => None,
        };
        if let Some(m) = m {
            return vec![tx(f, m)];
        }
    }
    if p.local.ends_with("ScrollBar") && p.text == "true" {
        return vec![tx(f, "ScrollAlways")];
    }
    if p.local == "UseAlways" || p.local == "Save" {
        return p.children.iter().map(|i| dp_node(f, &i.text)).collect();
    }
    if p.local.ends_with("Color") && nch && p.text != "true" && p.text != "false" {
        let c = color_def(&p.text);
        return vec![el(f, c.attrs, c.children, None)];
    }
    if p.local.ends_with("Font") && p.attr("kind").is_some() {
        let c = font_def(p);
        return vec![el(f, c.attrs, c.children, None)];
    }
    if p.local == "CommandSet" {
        return p
            .children
            .iter()
            .map(|c| tx("excludedCommands", c.text.clone()))
            .collect();
    }
    match shape_of(p) {
        Shape::Local => local(f, p),
        Shape::Type => convert_type(f, p, true),
        Shape::List => p
            .children
            .iter()
            .filter(|i| !i.text.is_empty())
            .map(|i| tx(f, i.text.clone()))
            .collect(),
        Shape::Empty => vec![],
        Shape::Text => {
            let t = if p.local.ends_with("Scroll")
                && !p.text.is_empty()
                && p.text.bytes().all(|c| c.is_ascii_lowercase())
            {
                p.text[..1].to_uppercase() + &p.text[1..]
            } else {
                enum_case(&p.text)
            };
            vec![tx(f, t)]
        }
        _ => vec![ch(f, record(p))],
    }
}

fn font_def(x: &Element) -> N {
    crate::to_edt::object::font_def_pub(x)
}
fn border_def(x: &Element) -> N {
    crate::to_edt::object::border_def_pub(x)
}

fn choice_value(v: &Element) -> N {
    if v.attr("type") == Some("v8:FixedArray") {
        return el(
            "value",
            xsi("core:FixedArrayValue"),
            v.children
                .iter()
                .map(|i| {
                    let mut inner = Vec::new();
                    if let Some(pr) = i.kid("Presentation") {
                        if !pr.children.is_empty() {
                            inner.extend(local("presentation", pr));
                        }
                    }
                    if let Some(iv) = i.kid("Value") {
                        inner.push(tv("value", iv).unwrap_or_else(|| tx("value", iv.text.clone())));
                    }
                    el(
                        "values",
                        xsi("form:FormChoiceListDesTimeValue"),
                        inner,
                        None,
                    )
                })
                .collect(),
            None,
        );
    }
    tv("value", v).unwrap_or_else(|| tx("value", v.text.clone()))
}
fn type_link(f: &str, p: &Element) -> N {
    let mut out = Vec::new();
    if let Some(li) = p.kid_text("LinkItem") {
        if !li.is_empty() && li != "0" {
            out.push(tx("linkItem", li));
        }
    }
    out.push(el(
        "datapath",
        xsi("form:DataPath"),
        vec![tx("segments", p.kid_text("DataPath").unwrap_or(""))],
        None,
    ));
    ch(f, out)
}
fn choice_parameter(it: &Element) -> N {
    let v = it.kid("value");
    let mut out = vec![tx("name", it.attr("name").unwrap_or(""))];
    if let Some(v) = v {
        if v.attr("nil") == Some("true") {
            out.push(el("value", xsi("core:UndefinedValue"), vec![], None));
        } else {
            let mut inner = Vec::new();
            if let Some(pr) = v.kid("Presentation") {
                if !pr.children.is_empty() {
                    inner.extend(local("presentation", pr));
                }
            }
            if let Some(iv) = v.kid("Value") {
                inner.push(choice_value(iv));
            }
            out.push(el(
                "value",
                xsi("form:FormChoiceListDesTimeValue"),
                inner,
                None,
            ));
        }
    } else if let Some(iv) = it.kid("Value") {
        out.push(choice_value(iv));
    }
    ch("choiceParameters", out)
}
fn choice_link(l: &Element) -> N {
    let mut out = vec![tx("name", l.kid_text("Name").unwrap_or(""))];
    if let Some(vc) = l.kid_text("ValueChange") {
        if !vc.is_empty() && vc != "Clear" {
            out.push(tx("changeMode", vc));
        }
    }
    out.push(el(
        "datapath",
        xsi("form:DataPath"),
        vec![tx("segments", l.kid_text("DataPath").unwrap_or(""))],
        None,
    ));
    ch("choiceParameterLinks", out)
}
fn choice_item(it: &Element) -> N {
    let v = it.kid("Value");
    let mut out = Vec::new();
    match v {
        Some(v) if v.attr("type") == Some("FormChoiceListDesTimeValue") => {
            if let Some(pr) = v.kid("Presentation") {
                out.extend(local("presentation", pr));
            }
            if let Some(inner) = v.kid("Value") {
                out.push(tv("value", inner).unwrap_or_else(|| tx("value", inner.text.clone())));
            }
            if let Some(r) = v.kid("Picture").and_then(|p| p.kid("Ref")) {
                out.push(el(
                    "picture",
                    xsi("core:PictureRef"),
                    vec![tx("picture", r.text.clone())],
                    None,
                ));
            }
        }
        Some(v) => out.push(tv("value", v).unwrap_or_else(|| tx("value", v.text.clone()))),
        None => {}
    }
    if let Some(cs) = it.kid_text("CheckState") {
        if !cs.is_empty() && cs != "0" {
            out.push(tx("checkState", cs));
        }
    }
    ch("choiceList", out)
}
fn record(p: &Element) -> Vec<N> {
    let mut out = Vec::new();
    for c in &p.children {
        if c.local == "variant" && c.text == "Custom" {
            continue;
        }
        out.extend(value(&lc(&c.local), c, p, None));
    }
    out
}

// ---------------------------------------------------------------- data composition items (form-dcs.mjs)

fn local_string(f: &str, x: &Element) -> N {
    if x.attr("type") == Some("v8:LocalStringType") {
        return ch(
            f,
            vec![ch(
                "localValue",
                x.children
                    .iter()
                    .map(|i| {
                        ch(
                            "content",
                            vec![
                                tx("key", i.kid_text("lang").unwrap_or("")),
                                tx("value", i.kid_text("content").unwrap_or("")),
                            ],
                        )
                    })
                    .collect(),
            )],
        );
    }
    ch(f, vec![tx("value", x.text.clone())])
}
fn dcs_value(f: &str, x: &Element) -> N {
    let v = |core: &str, text: Option<String>| {
        el(
            f,
            xsi(core),
            text.map(|t| vec![tx("value", t)]).unwrap_or_default(),
            None,
        )
    };
    match x.attr("type") {
        None => v("core:UndefinedValue", None),
        Some("xs:string") => v("core:StringValue", Some(x.text.clone())),
        Some("xs:decimal") => v("core:NumberValue", Some(x.text.clone())),
        Some("xs:dateTime") => v("core:DateValue", Some(x.text.clone())),
        Some("xs:boolean") => v(
            "core:BooleanValue",
            if x.text == "true" {
                Some("true".into())
            } else {
                None
            },
        ),
        Some("v8:UUID") => el(
            f,
            vec![a("xsi:type", "core:UuidValue"), a("value", x.text.clone())],
            vec![],
            None,
        ),
        Some("v8:StandardPeriod") => el(
            f,
            xsi("core:StandardPeriodValue"),
            vec![ch(
                "value",
                x.children
                    .iter()
                    .filter(|c| !(c.local == "variant" && c.text == "Custom"))
                    .map(|c| tx(c.local.clone(), c.text.clone()))
                    .collect(),
            )],
            None,
        ),
        Some("v8:Type") => v(
            "core:TypeValue",
            Some(strip_prefix_word(&x.text).to_string()),
        ),
        Some("xr:DesignTimeRef") => v("core:ReferenceValue", Some(x.text.clone())),
        Some("dcscor:DesignTimeValue") => el(
            f,
            xsi("core_1:DesignTimeValueValue"),
            vec![ch("value", vec![tx("value", x.text.clone())])],
            None,
        ),
        Some("dcscor:ChoiceParameters") => el(
            f,
            xsi("core_1:DataCompositionChoiceParameters"),
            x.children
                .iter()
                .map(|i| {
                    let mut c = vec![tx("name", i.kid_text("choiceParameter").unwrap_or(""))];
                    c.extend(
                        i.children
                            .iter()
                            .filter(|c| c.local == "value")
                            .map(|c| dcs_value("value", c)),
                    );
                    ch("items", c)
                })
                .collect(),
            None,
        ),
        Some("dcscor:TypeLink") => {
            let mut c = vec![ch(
                "field",
                vec![tx("value", x.kid_text("field").unwrap_or(""))],
            )];
            if let Some(li) = x.kid("linkItem") {
                c.push(tx("linkItem", li.text.clone()));
            }
            el(f, xsi("core_1:DataCompositionTypeLink"), c, None)
        }
        Some("v8ui:Color") => el(f, xsi("core:ColorValue"), vec![color_def(&x.text)], None),
        Some(t) => {
            if let Some(r) = t.strip_prefix("ent:") {
                return v(
                    "core:EnumValue",
                    Some(format!(
                        "http://g5.1c.ru/v8/dt/metadata/common#{r}/{}",
                        x.text
                    )),
                );
            }
            if let Some(r) = t.strip_prefix("dcsset:") {
                return v(
                    "core:EnumValue",
                    Some(format!(
                        "http://g5.1c.ru/v8/dt/data-composition-system/settings#{r}/{}",
                        x.text
                    )),
                );
            }
            warn(
                "drop",
                "dcs-unknown-value-type",
                &format!("{t}: written as an undefined value"),
            );
            v("core:UndefinedValue", None)
        }
    }
}
fn dcs_params(name: &str, x: &Element, item_attrs: Vec<(String, String)>) -> N {
    ch(
        name,
        x.children
            .iter()
            .map(|i| {
                let mut c = Vec::new();
                if i.kid_text("use") == Some("false") {
                    c.push(tx("use", "false"));
                }
                c.push(ch(
                    "parameter",
                    vec![tx("value", i.kid_text("parameter").unwrap_or(""))],
                ));
                c.extend(
                    i.children
                        .iter()
                        .filter(|c| c.local == "value")
                        .map(|c| dcs_value("values", c)),
                );
                el("items", item_attrs.clone(), c, None)
            })
            .collect(),
    )
}
fn dcs_prop(c: &Element) -> Vec<N> {
    match c.local.as_str() {
        "title" | "presentation" => return vec![local_string(&c.local, c)],
        "valueType" => return convert_type("valueType", c, true),
        "value" => return vec![dcs_value("values", c)],
        "orderExpression" => {
            let mut o = vec![tx("expression", c.kid_text("expression").unwrap_or(""))];
            if let Some(ot) = c.kid_text("orderType") {
                if !ot.is_empty() && ot != "Asc" {
                    o.push(tx("orderType", ot));
                }
            }
            if c.kid_text("autoOrder") == Some("true") {
                o.push(tx("autoOrder", "true"));
            }
            return vec![ch("orderExpression", o)];
        }
        "appearance" => {
            return vec![dcs_params(
                "appearance",
                c,
                xsi("settings:SettingsParameterValue"),
            )]
        }
        "inputParameters" => return vec![dcs_params("inputParameters", c, vec![])],
        "availableValue" => {
            return vec![ch(
                "availableValues",
                c.children
                    .iter()
                    .map(|v| {
                        if v.local == "value" {
                            dcs_value("value", v)
                        } else {
                            local_string(&v.local, v)
                        }
                    })
                    .collect(),
            )]
        }
        "useRestriction" | "valueListAllowed" if c.children.is_empty() && c.text == "false" => {
            return vec![]
        }
        _ => {}
    }
    if !c.children.is_empty() {
        return vec![ch(
            lc(&c.local),
            c.children.iter().flat_map(dcs_prop).collect(),
        )];
    }
    vec![tx(lc(&c.local), c.text.clone())]
}
fn dcs_item(p: &Element) -> N {
    let (f, xs): (String, Option<&str>) = match p.local.as_str() {
        "Field" => (
            "fields".into(),
            match p.attr("type") {
                Some("dcssch:DataSetFieldField") => {
                    Some("schema:DataCompositionSchemaDataSetField")
                }
                Some("dcssch:DataSetFieldNestedDataSet") => {
                    Some("schema:DataCompositionSchemaNestedDataSet")
                }
                Some("dcssch:DataSetFieldFolder") => {
                    Some("schema:DataCompositionSchemaDataSetFieldFolder")
                }
                _ => None,
            },
        ),
        "CalculatedField" => ("calculatedFields".into(), None),
        "Parameter" => ("parameters".into(), None),
        l => (lc(l), None),
    };
    let chn = p
        .children
        .iter()
        .flat_map(dcs_prop)
        .map(|mut n| {
            if f == "fields" && n.name == "orderExpression" {
                n.name = "orderExpressions".into();
            }
            n
        })
        .collect();
    el(f, xs.map(xsi).unwrap_or_default(), chn, None)
}

// ---------------------------------------------------------------- ordering

fn kind_of(k: &str) -> String {
    if let Some(i) = k.rfind('>') {
        k[i..].into()
    } else if k.contains('.') {
        ".".into()
    } else {
        String::new()
    }
}

fn sibling_orders(cx: &Ctx, ctx_key: &str, which: &str) -> Vec<Vec<String>> {
    let kind = kind_of(ctx_key);
    cx.schema
        .iter()
        .filter(|(k, e)| {
            k.as_str() != ctx_key
                && kind_of(k) == kind
                && e.get(which).is_some_and(|v| !v.is_null())
        })
        .map(|(_, e)| strs(e.get(which)))
        .collect()
}
fn vote(mut votes: Vec<(String, usize)>) -> Option<String> {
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
    Some(votes[0].0.clone())
}
fn add_vote(votes: &mut Vec<(String, usize)>, k: &str) {
    match votes.iter_mut().find(|(x, _)| x == k) {
        Some(v) => v.1 += 1,
        None => votes.push((k.into(), 1)),
    }
}
fn sibling_place(cx: &Ctx, ctx_key: &str, prop: &str) -> Option<String> {
    let kind = kind_of(ctx_key);
    let mut votes = Vec::new();
    for (k, e) in cx.schema {
        if k == ctx_key || kind_of(k) != kind {
            continue;
        }
        if let Some(p) = e
            .get("place")
            .and_then(|p| p.get(prop))
            .and_then(|v| v.as_str())
        {
            add_vote(&mut votes, p);
        }
    }
    let place = vote(votes)?;
    warn(
        "guess",
        "form-unseen-place",
        &format!("{ctx_key} {prop}: {place} as in contexts of the same kind"),
    );
    Some(place)
}
fn any_place(cx: &Ctx, ctx_key: &str, prop: &str, s: &Value) -> Option<String> {
    let ext = s.get("ext").and_then(|v| v.as_str()).unwrap_or("");
    if ext.is_empty() || ext == "-" {
        return None;
    }
    let mut votes = Vec::new();
    for e in cx.schema.values() {
        if let Some(p) = e
            .get("place")
            .and_then(|p| p.get(prop))
            .and_then(|v| v.as_str())
        {
            add_vote(&mut votes, p);
        }
    }
    let place = vote(votes)?;
    warn(
        "guess",
        "form-unseen-place",
        &format!("{ctx_key} {prop}: {place} as in most contexts"),
    );
    Some(place)
}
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
        add_vote(&mut votes, &pred);
    }
    let pred = vote(votes)?;
    Some(if pred.is_empty() {
        -0.5
    } else {
        rank[&pred] + 0.5
    })
}
fn ordered(
    cx: &Ctx,
    order: Option<&Value>,
    nodes: Vec<N>,
    ctx_key: Option<&str>,
    which: &str,
    from_xml: usize,
) -> Vec<N> {
    let order = strs(order);
    let rank: HashMap<String, f64> = order
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i as f64))
        .collect();
    let of: Vec<f64> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            if let Some(&r) = rank.get(&n.name) {
                return r;
            }
            let Some(ck) = ctx_key else { return 1e6 };
            if order.is_empty() {
                return 1e6;
            }
            let borrowed = borrowed_rank(&n.name, &rank, &sibling_orders(cx, ck, which));
            let next = if borrowed.is_none() && i < from_xml {
                nodes[i + 1..from_xml]
                    .iter()
                    .find(|m| rank.contains_key(&m.name))
            } else {
                None
            };
            let b = match next {
                Some(nx) => Some(rank[&nx.name] - 0.5),
                None => borrowed,
            };
            let Some(b) = b else { return 1e6 };
            warn(
                "guess",
                "form-unseen-order",
                &format!(
                    "{ck} {}: placed {}",
                    n.name,
                    match next {
                        Some(nx) => format!("before {} as in the dump", nx.name),
                        None => "as in contexts of the same kind".into(),
                    }
                ),
            );
            b + i as f64 * 1e-6
        })
        .collect();
    crate::to_edt::object::stable_sort(nodes, &of)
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
fn sget<'a>(s: &'a Value, k: &str) -> Option<&'a str> {
    s.get(k).and_then(|v| v.as_str())
}

fn from_tree(t: &Value) -> N {
    let attrs = t
        .get("attrs")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some((
                        p.first()?.as_str()?.to_string(),
                        p.get(1)
                            .map(|v| {
                                v.as_str()
                                    .map(String::from)
                                    .unwrap_or_else(|| v.to_string())
                            })
                            .unwrap_or_default(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let children = t
        .get("children")
        .and_then(|c| c.as_array())
        .map(|c| c.iter().map(from_tree).collect())
        .unwrap_or_default();
    let text = t.get("text").and_then(|v| match v {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    });
    el(
        t.get("name").and_then(|v| v.as_str()).unwrap_or(""),
        attrs,
        children,
        text,
    )
}

fn form_ext(cx: &Ctx, x: &Element) -> String {
    let main = x.kid("Attributes").and_then(|a| {
        a.children
            .iter()
            .find(|a| a.kid_text("MainAttribute") == Some("true"))
    });
    let t = match main {
        Some(m) => {
            let s = m
                .kid("Type")
                .and_then(|t| t.kid("Type"))
                .map(|t| t.text.as_str())
                .unwrap_or("");
            strip_prefix_word(s)
                .split('.')
                .next()
                .unwrap_or("")
                .to_string()
        }
        None => "-".into(),
    };
    // edt2xml writes the object of an external processor or report as EDT names it (`ExternalDataProcessor.X`,
    // as EDT's own export does), a Configurator dump as `ExternalDataProcessorObject.X`: both are the object
    let t = match t.as_str() {
        "ExternalDataProcessor" => "ExternalDataProcessorObject".to_string(),
        "ExternalReport" => "ExternalReportObject".to_string(),
        _ => t,
    };
    cx.schema
        .get("Form")
        .and_then(|f| f.get("extByMain"))
        .and_then(|m| m.get(&t))
        .and_then(|v| v.as_str())
        .unwrap_or("-")
        .to_string()
}

fn injected_of(cx: &Ctx, s: &Value) -> Vec<(String, Value, String, String)> {
    let mut inj: Map<String, Value> = s
        .get("inject")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    if let Some(im) = s.get("injectModes").and_then(|v| v.as_object()) {
        for (k, modes) in im {
            match modes
                .as_object()
                .and_then(|m| pick_mode(m, cx.mode))
                .filter(|v| !v.is_null() && v != &Value::Bool(false))
            {
                Some(v) => {
                    inj.insert(k.clone(), v);
                }
                None => {
                    inj.shift_remove(k);
                }
            }
        }
    }
    inj.into_iter()
        .map(|(k, v)| {
            let w = k.split(':').next().unwrap_or("").to_string();
            let f = k[k.find(':').map(|i| i + 1).unwrap_or(0)..].to_lowercase();
            (k, v, w, f)
        })
        .collect()
}

// ---------------------------------------------------------------- nodes

const STRUCT: [&str; 17] = [
    "ChildItems",
    "ContextMenu",
    "ExtendedTooltip",
    "AutoCommandBar",
    "SearchStringAddition",
    "ViewStatusAddition",
    "SearchControlAddition",
    "Events",
    "Attributes",
    "Commands",
    "Parameters",
    "Columns",
    "CommandInterface",
    "ConditionalAppearance",
    "Settings",
    "ListSettings",
    "Table",
];
const COMPANION: [(&str, &str); 7] = [
    ("ContextMenu", "contextMenu"),
    ("ExtendedTooltip", "extendedTooltip"),
    ("AutoCommandBar", "autoCommandBar"),
    ("SearchStringAddition", "searchStringAddition"),
    ("ViewStatusAddition", "viewStatusAddition"),
    ("SearchControlAddition", "searchControlAddition"),
    ("Table", "autoTable"),
];

fn item_key(x: &Element) -> String {
    match x.kid_text("Type") {
        Some(t)
            if matches!(
                x.local.as_str(),
                "Button"
                    | "UsualGroup"
                    | "Popup"
                    | "LabelDecoration"
                    | "PictureDecoration"
                    | "ButtonGroup"
            ) =>
        {
            format!("{}[{t}]", x.local)
        }
        _ => x.local.clone(),
    }
}

fn node(
    cx: &Ctx,
    ctx_key: &str,
    x: &Element,
    parent: Option<&Element>,
    edt_name: &str,
    ext_kind: Option<&str>,
) -> N {
    if !cx.schema.contains_key(ctx_key) {
        warn("guess", "form-unseen-context", ctx_key);
    }
    let empty_s = Value::Object(Map::new());
    let s = cx.schema.get(ctx_key).unwrap_or(&empty_s);
    let mut item: Vec<N> = Vec::new();
    let mut ext: Vec<N> = Vec::new();
    let mut set: HashSet<String> = HashSet::new();
    let mut injected_ids: Vec<usize> = Vec::new(); // (list tag << 32 | index) of injected nodes
    let name = x.attr("name");
    let id = x.attr("id");
    if let Some(n) = name {
        item.push(tx(
            "name",
            if n.is_empty() && edt_name == "autoCommandBar" {
                "FormCommandBar"
            } else {
                n
            },
        ));
    }
    if let Some(i) = id {
        if !(i == "0" && ctx_key == "Attribute") {
            item.push(tx("id", i));
        }
    }
    let auto_edit = x
        .children
        .iter()
        .any(|c| c.local == "AutoEditMode" && c.text == "true");
    let props = form_props(x);
    let seen = s.get("seen").filter(|v| !v.is_null());
    for (i, p) in props.iter().enumerate() {
        if STRUCT.contains(&p.local.as_str()) {
            continue;
        }
        let mut calls: Option<Vec<&Element>> = None;
        if plain_action(p) && p.attr("callType").is_some() {
            let actions: Vec<&Element> = props.iter().filter(|q| plain_action(q)).collect();
            if actions.len() > 1 && actions.iter().all(|q| q.attr("callType").is_some()) {
                if !std::ptr::eq(actions[0], p) {
                    continue;
                }
                calls = Some(actions);
            }
        }
        if calls.is_none() && plain_action(p) && props[i + 1..].iter().any(plain_action) {
            warn(
                "loss",
                "form-repeated-action",
                &format!("{ctx_key} {}: {}", name.unwrap_or(""), p.text),
            );
            continue;
        }
        if auto_edit && p.local == "AutoEditMode" {
            continue;
        }
        if p.local == "DataPath" && ctx_key.ends_with("GanttChartField>Table") {
            let pdp = parent.and_then(|q| q.kid_text("DataPath")).unwrap_or("");
            if p.text != pdp {
                warn(
                    "loss",
                    "form-gantt-table-path",
                    &format!(
                        "{}: EDT keeps no data path of the table, the field's is written back",
                        name.unwrap_or("undefined")
                    ),
                );
            }
            continue;
        }
        if p.local == "ShowCommandBar" && p.text == "auto" && ctx_key == "Table" {
            set.insert("showcommandbar".into());
            item.push(tx("showCommandBarNeedDereferenced", "true"));
            continue;
        }
        if auto_edit && p.local == "EditMode" && p.text == "EnterOnInput" {
            set.insert("editmode".into());
            item.push(tx("editMode", "Auto"));
            continue;
        }
        let st = sget(s, "type");
        if p.local == "Type"
            && st.is_some_and(|t| !t.is_empty() && t != "-")
            && p.children.is_empty()
        {
            continue;
        }
        let unseen = seen.is_some() && !strs(seen).contains(&p.local);
        let place = s
            .get("place")
            .and_then(|pl| pl.get(&p.local))
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| {
                if unseen {
                    sibling_place(cx, ctx_key, &p.local)
                        .or_else(|| any_place(cx, ctx_key, &p.local, s))
                } else {
                    None
                }
            });
        if unseen {
            warn(
                "guess",
                "form-unseen-property",
                &format!("{ctx_key} {}", p.local),
            );
        }
        let (where_, f) = match &place {
            Some(pl) => {
                let mut sp = pl.splitn(3, ':');
                (
                    sp.next().unwrap_or("").to_string(),
                    sp.next().unwrap_or("undefined").to_string(),
                )
            }
            None => ("item".into(), form_feature(ctx_key, &p.local)),
        };
        set.insert(f.to_lowercase());
        // Learned from the EDT export of a 2.20/8.3.16 configuration (УТ 11): there every usual group
        // with Behavior=Usual in XML is written with behavior=Auto (15 417 of 15 417 groups).
        if cx.mode == USUAL_AS_AUTO_MODE && ctx_key.starts_with("UsualGroup") && p.local == "Behavior" && p.text == "Usual" {
            ext.push(tx("behavior", "Auto"));
            continue;
        }
        // A chart field's width 0 is EMF's default, which EDT does not write (the platform builds such a field from
        // EDT as Width 0, and edt2xml reads the missing width back so); the width the XML leaves out is the 50
        // injected below, which EDT does write.
        if ctx_key == "ChartField" && p.local == "Width" && p.text == "0" && p.children.is_empty() {
            continue;
        }
        if let Some(d) = s.get("emfDefault").and_then(|e| e.get(&p.local)) {
            if !d.is_null() && d.as_str() == Some(p.text.as_str()) && p.children.is_empty() {
                continue;
            }
        }
        let target = if where_ == "ext" { &mut ext } else { &mut item };
        if p.local == "CommandSet" && ctx_key.starts_with("GraphicalSchemaField") {
            target.extend(p.children.iter().map(|c| {
                tx(
                    "excludedCommands",
                    match c.text.as_str() {
                        "AlignLeft" => "AlignHLeft",
                        "AlignCenter" => "AlignHCenter",
                        "AlignRight" => "AlignHRight",
                        t => t,
                    },
                )
            }));
            continue;
        }
        target.extend(value(&f, p, x, calls.as_deref()));
    }
    let from_xml_item = item.len();
    let from_xml_ext = ext.len();
    let stn = x.kid("Settings");
    let st_type = stn.and_then(|s| s.attr("type"));
    let settings: Vec<N> = if st_type == Some("v8:TypeDescription") {
        let t = convert_type("itemValueType", stn.unwrap(), true);
        if t.is_empty() {
            vec![empty("itemValueType")]
        } else {
            t
        }
    } else if st_type == Some("DynamicList") {
        node(
            cx,
            &format!("{ctx_key}.Settings[DynamicList]"),
            stn.unwrap(),
            Some(x),
            "extInfo",
            None,
        )
        .children
    } else if ctx_key == "Attribute"
        && type_key_of(x, &cx.attr_types) == "ValueListType"
        && x.kid("Type").map(|t| t.children.len()) == Some(1)
    {
        vec![empty("itemValueType")]
    } else {
        vec![]
    };
    for n in &settings {
        set.insert(n.name.to_lowercase());
    }
    ext.extend(settings);
    let ext_by_type = s
        .get("extByType")
        .and_then(|m| m.get(type_key_of(x, &cx.attr_types)))
        .and_then(|v| v.as_str());
    for (k, v, where_, feature) in injected_of(cx, s) {
        if set.contains(&feature) {
            continue;
        }
        if where_ == "ext" {
            if let Some(allowed) = s
                .get("injectExt")
                .and_then(|m| m.get(&k))
                .filter(|v| !v.is_null())
            {
                let kind = ext_kind.or(ext_by_type).or(sget(s, "ext")).unwrap_or("-");
                if !strs(Some(allowed)).iter().any(|a| a == kind) {
                    continue;
                }
            }
        }
        let n = from_tree(&v);
        if where_ == "ext" {
            injected_ids.push((1 << 32) | ext.len());
            ext.push(n);
        } else {
            injected_ids.push(item.len());
            item.push(n);
        }
    }
    if ctx_key == "Form"
        && !set.contains("repostonwrite")
        && !ext.iter().any(|n| n.name == "repostOnWrite")
        && ext_kind.or(sget(s, "ext")) == Some("form:DocumentFormExtInfo")
    {
        ext.push(tx("repostOnWrite", "true"));
    }
    if let Some(ev) = x.kid("Events") {
        for e in ev.kids_named("Event") {
            let ev_name = e.attr("name").unwrap_or("undefined");
            let h = match e.attr("callType") {
                Some(call) => {
                    let mut c = vec![tx("event", ev_name), tx("name", e.text.clone())];
                    if call != "Before" {
                        c.push(tx("callType", call));
                    }
                    el("handlers", xsi("form:EventHandlerExtension"), c, None)
                }
                None => ch(
                    "handlers",
                    vec![tx("event", ev_name), tx("name", e.text.clone())],
                ),
            };
            let mut place = s
                .get("place")
                .and_then(|p| p.get(format!("event:{ev_name}")))
                .and_then(|v| v.as_str())
                .map(String::from);
            if place.is_none() && s.get("place").is_some_and(|p| !p.is_null()) {
                let p = if ev_name == "ValueChoice" {
                    "ext"
                } else {
                    "item"
                };
                warn(
                    "guess",
                    "form-unseen-event",
                    &format!(
                        "{ctx_key} {ev_name}: placed in {}",
                        if p == "ext" { "extInfo" } else { "the item" }
                    ),
                );
                place = Some(p.into());
            }
            if place.as_deref() == Some("ext") {
                ext.push(h);
            } else {
                item.push(h);
            }
        }
    }
    if let Some(cols) = x.kid("Columns") {
        if ctx_key == "Attribute" || ctx_key == "Parameter" {
            let ck = format!("{ctx_key}.Column");
            for c in &cols.children {
                if c.local == "AdditionalColumns" {
                    let mut v = vec![el(
                        "tablePath",
                        xsi("form:DataPath"),
                        vec![tx("segments", c.attr("table").unwrap_or(""))],
                        None,
                    )];
                    v.extend(
                        c.children
                            .iter()
                            .map(|k| node(cx, &ck, k, Some(c), "columns", None)),
                    );
                    item.push(ch("additionalColumns", v));
                } else {
                    item.push(node(cx, &ck, c, Some(cols), "columns", None));
                }
            }
        }
    }
    let ext_order = s.get("extOrder");
    let item_order = s.get("itemOrder");
    for (tag, f) in COMPANION {
        let Some(c) = x.kid(tag) else { continue };
        let in_ext = f == "autoTable"
            || (strs(ext_order).iter().any(|n| n == f) && !strs(item_order).iter().any(|n| n == f));
        let mut own: Element = c.clone();
        if f == "autoTable" && c.kid_text("DataPath") == x.kid_text("DataPath") {
            own.children.retain(|k| k.local != "DataPath");
        }
        if f == "extendedTooltip"
            && c.children
                .iter()
                .any(|k| k.local == "Visible" || k.local == "Enabled")
        {
            warn(
                "loss",
                "form-tooltip-visibility",
                &format!(
                    "{}: EDT drops Visible / Enabled of an extended tooltip",
                    c.attr("name").unwrap_or("undefined")
                ),
            );
            own = c.clone();
            own.children
                .retain(|k| k.local != "Visible" && k.local != "Enabled");
        }
        let n = node(cx, &format!("{ctx_key}>{tag}"), &own, Some(x), f, None);
        if in_ext {
            ext.push(n);
        } else {
            item.push(n);
        }
    }
    if let Some(ci) = x.kid("ChildItems") {
        for c in &ci.children {
            item.push(node(cx, &item_key(c), c, Some(ci), "items", None));
        }
    }
    if let Some(t) = sget(s, "type").filter(|t| !t.is_empty() && *t != "-") {
        item.push(tx("type", t));
    }
    let ext_type = ext_kind.or(ext_by_type).or(sget(s, "ext"));
    // A learned constant never doubles an element the XML produced.
    let dedupe = |list: &mut Vec<N>, tag: usize| {
        let mut i = list.len();
        while i > 0 {
            i -= 1;
            if injected_ids.contains(&((tag << 32) | i))
                && list
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != i && o.name == list[i].name)
            {
                list.remove(i);
            }
        }
    };
    dedupe(&mut item, 0);
    dedupe(&mut ext, 1);
    if let Some(et) = ext_type.filter(|t| !t.is_empty() && *t != "-") {
        item.push(el(
            "extInfo",
            xsi(et),
            ordered(cx, ext_order, ext, Some(ctx_key), "extOrder", from_xml_ext),
            None,
        ));
    }
    let attrs = sget(s, "xsi")
        .filter(|t| !t.is_empty() && *t != "-")
        .map(xsi)
        .unwrap_or_default();
    el(
        edt_name,
        attrs,
        ordered(
            cx,
            item_order,
            item,
            Some(ctx_key),
            "itemOrder",
            from_xml_item,
        ),
        None,
    )
}

fn command_interface(x: &Element) -> N {
    let ci = x.kid("CommandInterface");
    let part = |tag: &str, f: &str| -> N {
        let p = ci.and_then(|c| c.kid(tag));
        ch(
            f,
            p.map(|p| {
                p.children
                    .iter()
                    .map(|it| {
                        let mut r = vec![tx("command", it.kid_text("Command").unwrap_or(""))];
                        let ty = it.kid_text("Type").filter(|t| !t.is_empty());
                        if let Some(t) = ty {
                            if t != "Auto" {
                                r.push(tx("type", t));
                            }
                        }
                        if let (Some(at), Some(t)) =
                            (it.kid_text("Attribute").filter(|a| !a.is_empty()), ty)
                        {
                            if t != "Auto" {
                                r.push(dp_node("commandParameter", at));
                            }
                        }
                        let group = it.kid_text("CommandGroup").filter(|g| !g.is_empty());
                        let index = it.kid_text("Index");
                        if let Some(g) = group {
                            r.push(tx("group", g));
                        }
                        if group.is_some() || index.is_some_and(|i| !i.is_empty()) {
                            r.push(tx("index", index.unwrap_or("0")));
                        }
                        if let Some(v) = it.kid("Visible") {
                            r.push(adjustable("userVisible", v));
                        } else if it.kid_text("DefaultVisible") == Some("false") {
                            r.push(ch("userVisible", vec![tx("common", "true")]));
                        }
                        ch("cmiFragmentRecord", r)
                    })
                    .collect()
            })
            .unwrap_or_default(),
        )
    };
    ch(
        "commandInterface",
        vec![
            part("NavigationPanel", "navigationPanel"),
            part("CommandBar", "commandBar"),
        ],
    )
}

fn list(cx: &Ctx, ctx_key: &str, parent: &Element, tag: &str, edt_name: &str) -> Vec<N> {
    match parent.kid(tag) {
        Some(xs) => xs
            .children
            .iter()
            .filter(|x| x.local != "ConditionalAppearance")
            .map(|x| node(cx, ctx_key, x, Some(xs), edt_name, None))
            .collect(),
        None => vec![],
    }
}

// ---------------------------------------------------------------- form files (form-files.mjs)

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
const NS_DCSSCA: &str = r#"xmlns="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:ent="http://v8.1c.ru/8.1/data/enterprise" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows""#;
const NS_DCSS: &str = r#"xmlns="http://v8.1c.ru/8.1/data-composition-system/settings" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:dcscor="http://v8.1c.ru/8.1/data-composition-system/core""#;
const MXL_NS: &str = r#"xmlns="http://v8.1c.ru/8.2/data/spreadsheet" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance""#;
const PAL: &str = r#"xmlns:pal="http://v8.1c.ru/8.1/data/ui/colors/palette""#;
const LF: &str = r#"xmlns:lf="http://v8.1c.ru/8.2/managed-application/logform""#;
fn ns85(ns: &str, lf: bool) -> String {
    ns.replacen(
        "xmlns:style=",
        &format!(
            "{}{PAL} xmlns:style=",
            if lf { format!("{LF} ") } else { String::new() }
        ),
        1,
    )
}

static GEN_PFX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bd(\d+)p(\d+)([:=])").unwrap());
fn shift_prefixes(l: &str, depth: i64) -> String {
    GEN_PFX
        .replace_all(l, |c: &regex::Captures| {
            format!(
                "d{}p{}{}",
                c[1].parse::<i64>().unwrap() - depth,
                &c[2],
                &c[3]
            )
        })
        .into_owned()
}
fn split_lines(inner: &str) -> Vec<String> {
    let v: Vec<&str> = crate::re!(r"\r?\n").split(inner).collect();
    let n = v.len();
    v.into_iter()
        .enumerate()
        .filter(|(i, l)| *i < n - 1 || !l.is_empty())
        .map(|(_, l)| l.to_string())
        .collect()
}
fn rebase(inner: &str, depth: usize) -> Vec<String> {
    static EMPTY_APP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\t*<dcsset:appearance/>$").unwrap());
    static EMPTY_DP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\t*<dcsset:dataParameters/>$").unwrap());
    static PIC: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^(\t*<dcscor:value) xsi:type="xr:Picture"/>$"#).unwrap());
    static COLOR_ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(xsi:type="v8ui:Color">)(0:[0-9a-f-]{36})<"#).unwrap());
    static DCSSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(/?)dcsset:").unwrap());
    let cut = Regex::new(&format!(r"^\t{{{depth}}}")).unwrap();
    split_lines(inner)
        .into_iter()
        .filter(|l| !EMPTY_APP.is_match(l) && !EMPTY_DP.is_match(l))
        .map(|l| {
            if let Some(c) = PIC.captures(&l) {
                warn(
                    "loss",
                    "dcs-empty-picture",
                    "EDT keeps an empty picture as nil",
                );
                format!("{} xsi:nil=\"true\"/>", &c[1])
            } else {
                l
            }
        })
        .map(|l| {
            if let Some(c) = COLOR_ID.captures(&l) {
                warn(
                    "loss",
                    "dcs-color-by-id",
                    &format!("{}: EDT writes a color by id as #FFFF00", &c[2]),
                );
                COLOR_ID.replacen(&l, 1, "${1}#FFFF00<").into_owned()
            } else {
                l
            }
        })
        .map(|l| {
            let l = cut.replacen(&l, 1, "").into_owned();
            let l = DCSSET
                .replace_all(&l, "<$1")
                .replace("xsi:type=\"dcsset:", "xsi:type=\"");
            shift_prefixes(&l, depth as i64)
        })
        .collect()
}
fn dcs_file(root: &str, ns: &str, lines: Vec<String>) -> Vec<u8> {
    let mut v = vec![HEAD.to_string()];
    if lines.is_empty() {
        v.push(format!("<{root} {ns}/>"));
    } else {
        v.push(format!("<{root} {ns}>"));
        v.extend(lines);
        v.push(format!("</{root}>"));
    }
    (v.join("\r\n") + "\r\n").into_bytes()
}
fn mxl_file(inner: &str, v85: bool) -> Vec<u8> {
    static MXL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(/?)mxl:").unwrap());
    static FONT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(\t*<font )([^>]*?)(/?>)$").unwrap());
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(\w+)="[^"]*""#).unwrap());
    const V8_ITEM: &str = r#"<v8:item xmlns:v8="http://v8.1c.ru/8.1/data/core">"#;
    let lines: Vec<String> = split_lines(inner)
        .into_iter()
        .map(|l| {
            let l = l.strip_prefix("\t\t\t").map(String::from).unwrap_or(l);
            let l = MXL
                .replace_all(&l, "<$1")
                .replace("xsi:type=\"mxl:", "xsi:type=\"");
            let l = shift_prefixes(&l, 3);
            let l = match FONT.captures(&l) {
                Some(c) => {
                    let mut at: Vec<&str> = ATTR.find_iter(&c[2]).map(|m| m.as_str()).collect();
                    at.sort();
                    format!("{}{}{}", &c[1], at.join(" "), &c[3])
                }
                None => l,
            };
            l.replacen("<v8:item>", V8_ITEM, 1)
        })
        .collect();
    let items = lines.iter().filter(|l| l.contains(V8_ITEM)).count();
    let fonts = lines
        .iter()
        .filter(|l| l.trim_start_matches('\t').starts_with("<font "))
        .count();
    if items > 1 || fonts > 1 {
        warn(
            "guess",
            "form-mxl-reserialize",
            &format!("{items} text items, {fonts} fonts: the rule is from one sample"),
        );
    }
    let mut v = vec![
        HEAD.to_string(),
        format!(
            "<document {}>",
            if v85 {
                ns85(MXL_NS, false)
            } else {
                MXL_NS.into()
            }
        ),
    ];
    v.extend(lines);
    v.push("</document>".into());
    v.join("\r\n").into_bytes()
}
fn form_files(text: &str, v85: bool) -> Vec<(String, Vec<u8>)> {
    static CA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?ms)^\t\t<ConditionalAppearance>\r?\n(.*?)^\t\t</ConditionalAppearance>")
            .unwrap()
    });
    static ATTR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?ms)^\t\t<Attribute name="([^"]+)"[^>]*>\r?\n(.*?)^\t\t</Attribute>"#)
            .unwrap()
    });
    static SD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?ms)^\t\t\t<Settings [^>]*xsi:type="mxl:SpreadsheetDocument">\r?\n(.*?)^\t\t\t</Settings>"#).unwrap()
    });
    static LS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?ms)^\t\t\t\t<ListSettings>\r?\n(.*?)^\t\t\t\t</ListSettings>").unwrap()
    });
    static LF_LOCAL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"^(\t*)(<[^ >]+) xsi:type="(lf|ent):"#).unwrap());
    let mut out = Vec::new();
    if let Some(c) = CA.captures(text) {
        out.push((
            "ConditionalAppearance.dcssca".to_string(),
            dcs_file(
                "ConditionalAppearance",
                &if v85 {
                    ns85(NS_DCSSCA, true)
                } else {
                    NS_DCSSCA.into()
                },
                rebase(&c[1], 2),
            ),
        ));
    }
    for m in ATTR.captures_iter(text) {
        if let Some(sd) = SD.captures(&m[2]) {
            out.push((
                format!("Attributes/{}/ExtInfo/SpreadsheetData.mxlx", &m[1]),
                mxl_file(&sd[1], v85),
            ));
        }
        if let Some(ls) = LS.captures(&m[2]) {
            let lines = rebase(&ls[1], 4)
                .into_iter()
                .map(|l| match LF_LOCAL.captures(&l) {
                    Some(c) => {
                        let depth = c[1].len() + 1;
                        let ns = if &c[3] == "lf" {
                            "http://v8.1c.ru/8.2/managed-application/logform"
                        } else {
                            "http://v8.1c.ru/8.1/data/enterprise"
                        };
                        LF_LOCAL
                            .replacen(
                                &l,
                                1,
                                regex::NoExpand(&format!(
                                    "{}{} xmlns:d{depth}p1=\"{ns}\" xsi:type=\"d{depth}p1:",
                                    &c[1], &c[2]
                                )),
                            )
                            .into_owned()
                    }
                    None => l,
                })
                .collect();
            out.push((
                format!("Attributes/{}/ExtInfo/ListSettings.dcss", &m[1]),
                dcs_file(
                    "Settings",
                    &if v85 {
                        ns85(NS_DCSS, false)
                    } else {
                        NS_DCSS.into()
                    },
                    lines,
                ),
            ));
        }
    }
    out
}

// ---------------------------------------------------------------- entry

struct Compat {
    compat: i64,
    mode: i64,
    format85: bool,
    extension: bool,
    external: bool,
}
/// A form mode given by hand (`--mode 2.20/8.3.16` or `--mode 8.3.16`): format and compatibility
/// in place of the ones read from the dump.
static MODE_OVERRIDE: std::sync::OnceLock<(Option<String>, i64)> = std::sync::OnceLock::new();

/// Parses and sets the hand-given mode; an error names what is wrong with it.
pub fn set_mode_override(v: &str) -> std::result::Result<(), String> {
    let (f, c) = match v.split_once('/') {
        Some((f, c)) => (Some(f.trim().to_string()), c.trim()),
        None => (None, v.trim()),
    };
    if f.as_deref().is_some_and(|f| !crate::re!(r"^\d+\.\d+$").is_match(f)) {
        return Err(format!("формат «{}» не в виде 2.20", f.unwrap()));
    }
    if !crate::re!(r"^\d+\.\d+\.\d+$").is_match(c) {
        return Err(format!("режим совместимости «{c}» не в виде 8.3.16"));
    }
    let _ = MODE_OVERRIDE.set((f, compat_num(c)));
    Ok(())
}

fn compat_of(root: &Path) -> Compat {
    let mut c = compat_of_dump(root);
    if let Some((f, n)) = MODE_OVERRIDE.get() {
        let format = f.clone().unwrap_or_else(|| format_for(*n).into());
        c.compat = *n;
        c.format85 = format.as_str() >= "2.21";
        c.mode = project_mode_num(Some(&format), *n);
    }
    c
}

fn compat_of_dump(root: &Path) -> Compat {
    let mut n = 8_003_027;
    let mut format: Option<String> = None;
    let (mut extension, mut external) = (false, false);
    match read_file(root, "Configuration.xml") {
        Ok(b) => {
            let t = String::from_utf8_lossy(&b);
            extension = t.contains("<ObjectBelonging>Adopted</ObjectBelonging>");
            if let Some(c) =
                crate::re!(r"<CompatibilityMode>Version(\d+_\d+_\d+)</CompatibilityMode>")
                    .captures(&t)
            {
                n = compat_num(&c[1].replace('_', "."));
            }
            format = format_of_xml(&t);
        }
        Err(_) => {
            if let Some((f, c)) = external_dump_mode(root) {
                format = f;
                n = c;
                external = true;
            }
        }
    }
    let f85 = format
        .clone()
        .unwrap_or_else(|| format_for(n).into())
        .as_str()
        >= "2.21";
    Compat {
        compat: n,
        mode: project_mode_num(format.as_deref(), n),
        format85: f85,
        extension,
        external,
    }
}

pub type Extra = Vec<(String, Vec<u8>)>;

pub fn form_to_edt(root: &Path, rel: &str) -> Result<(Vec<u8>, Extra)> {
    let text0 = String::from_utf8_lossy(&read_file(root, rel)?).into_owned();
    form_text_to_edt(&text0, compat_of(root))
}

/// The Form.xml text of a form of the EDT project `src` (`<проект>/src`), at `rel` (`Catalogs/X/Forms/F/Form.form`),
/// back to Form.form: the mode is the project's (Configuration.mdo, DT-INF/PROJECT.PMF), as `form_to_xml` reads it.
pub fn form_xml_to_edt_of_project(src: &Path, rel: &str, xml: &str) -> Result<(Vec<u8>, Extra)> {
    let (c, e) = crate::from_edt::form::config_mode(src);
    let extension = crate::from_edt::object::is_extension_project(src);
    let n = c.or(if extension { e } else { None }).map_or(8_003_027, |c| compat_num(&c));
    let format = crate::from_edt::object::format_of_project(src, n);
    let c = Compat {
        compat: n,
        mode: project_mode_num(Some(&format), n),
        format85: format.as_str() >= "2.21",
        extension,
        external: crate::from_edt::form::is_external_form(rel),
    };
    form_text_to_edt(xml, c)
}

fn form_text_to_edt(text0: &str, c: Compat) -> Result<(Vec<u8>, Extra)> {
    let schema_v: &'static Value = if c.external {
        &FORM_OBJ
    } else if c.extension {
        &FORM_EXT
    } else {
        &FORM
    };
    let key = schema_v as *const Value as usize;
    let learned = MODES.with(|m| {
        m.borrow_mut()
            .entry(key)
            .or_insert_with(|| {
                let mut s = HashSet::new();
                learned_modes(schema_v, &mut s);
                s
            })
            .clone()
    });
    if !learned.is_empty()
        && !learned.contains(&c.mode)
        && UNLEARNED.with(|u| u.borrow_mut().insert(c.mode))
    {
        let (m, pc) = (c.mode, c.compat);
        warn(
            "guess",
            "form-mode-not-learned",
            &format!(
                "mode {}.{}/{}.{}.{} is not learned: form defaults of the nearest learned mode",
                m / 10_000_000_000,
                (m / 100_000_000) % 100,
                pc / 1_000_000,
                (pc / 1000) % 1000,
                pc % 1000
            ),
        );
    }
    if text0.contains("\t<BaseForm") {
        warn(
            "drop",
            "form-base-form",
            "a borrowed form's base form (BaseForm) is not converted yet",
        );
    }
    let x = parse::parse(text0)?;
    let mut cx = Ctx {
        schema: schema_v.as_object().unwrap(),
        mode: c.mode,
        attr_types: HashMap::new(),
    };
    let ext_kind = form_ext(&cx, &x);
    cx.attr_types = attribute_types(&x);
    let mut body = node(&cx, "Form", &x, None, "form:Form", Some(&ext_kind));
    body.children.push(command_interface(&x));
    body.children
        .extend(list(&cx, "Attribute", &x, "Attributes", "attributes"));
    body.children
        .extend(list(&cx, "Command", &x, "Commands", "formCommands"));
    body.children
        .extend(list(&cx, "Parameter", &x, "Parameters", "parameters"));
    let fo = cx.schema.get("Form").and_then(|f| f.get("itemOrder"));
    let children = std::mem::take(&mut body.children);
    body.children = ordered(&cx, fo, children, None, "", 0);
    let ns_of = |p: &str| -> Option<&'static str> {
        Some(match p {
            "core" => "http://g5.1c.ru/v8/dt/mcore",
            "form" => "http://g5.1c.ru/v8/dt/form",
            "schema" => "http://g5.1c.ru/v8/dt/data-composition-system/schema",
            "settings" => "http://g5.1c.ru/v8/dt/data-composition-system/settings",
            "core_1" => "http://g5.1c.ru/v8/dt/data-composition-system/core",
            _ => return None,
        })
    };
    let mut used: Vec<String> = vec!["form".into()];
    let mut has_xsi = false;
    fn scan(n: &N, used: &mut Vec<String>, has_xsi: &mut bool) {
        for (k, v) in &n.attrs {
            if k == "xsi:type" {
                *has_xsi = true;
                if let Some(i) = v.find(':') {
                    let p = v[..i].to_string();
                    if !used.contains(&p) {
                        used.push(p);
                    }
                }
            }
        }
        for c in &n.children {
            scan(c, used, has_xsi);
        }
    }
    scan(&body, &mut used, &mut has_xsi);
    used.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut attrs = if has_xsi {
        vec![a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance")]
    } else {
        vec![]
    };
    for p in &used {
        let ns = ns_of(p);
        if ns.is_none() {
            warn("guess", "form-unknown-namespace", p);
        }
        attrs.push(a(
            &format!("xmlns:{p}"),
            ns.map(String::from)
                .unwrap_or_else(|| format!("urn:unknown:{p}")),
        ));
    }
    attrs.extend(std::mem::take(&mut body.attrs));
    body.attrs = attrs;
    let mut extra = form_files(text0, c.format85);
    if let Some(at) = x.kid("Attributes") {
        for a in at.kids_named("Attribute") {
            let t = a.kid("Settings").and_then(|s| s.attr("type")).unwrap_or("");
            if t.ends_with(":FlowchartContextType")
                || t.ends_with(":Planner")
                || ["Chart", "GanttChart", "Dendrogram"]
                    .iter()
                    .any(|k| t.ends_with(&format!(":{k}")))
            {
                warn(
                    "drop",
                    "form-attribute-model",
                    &format!(
                        "{}: {t} settings are not converted yet",
                        a.attr("name").unwrap_or("")
                    ),
                );
            }
        }
    }
    Ok((serialize_edt(&body), std::mem::take(&mut extra)))
}

#[allow(dead_code)]
fn _unused(_: &Element) -> Vec<N> {
    vec![]
}
