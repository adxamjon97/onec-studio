//! Значения формы, которые шаблоны не выражают: описания типов, цвета, шрифты, рамки, булевы по ролям,
//! командный интерфейс, типизированные значения, списки выбора. Перенос form-rev-values.mjs (v8conv, MIT).
use super::form::{el, txt_el, Dq, F};
use crate::tree::parse::Element;
use serde_json::Value;
use std::sync::OnceLock;

fn kt<'a>(e: &'a Element, n: &str) -> Option<&'a str> {
    e.kid(n).map(|k| k.text.as_str())
}

fn types_table() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| super::object::rev_get("@types").map(|v| (*v).clone()).unwrap_or(Value::Null))
}
fn value_types() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| super::object::rev_get("@valueTypes").map(|v| (*v).clone()).unwrap_or(Value::Null))
}

struct XType {
    tag: String,
    text: String,
    dq: Option<Dq>,
}

/// Имя типа EDT -> его XML: тег, текст, пространство имён на самом элементе.
fn xml_type(learned: &Value, name: &str) -> XType {
    if let Some(l) = learned.get(name) {
        if let Some(dq) = l.get("dq") {
            return XType {
                tag: l["tag"].as_str().unwrap_or("v8:Type").into(),
                text: String::new(),
                dq: Some(Dq {
                    ns: dq["ns"].as_str().unwrap_or("").into(),
                    local: dq["local"].as_str().unwrap_or("").into(),
                    pfx: dq.get("pfx").and_then(|p| p.as_str()).map(String::from),
                }),
            };
        }
    } else {
        let sp: Option<(&str, Option<&str>, Option<&str>)> = match name {
            "SpreadsheetDocument" => Some(("http://v8.1c.ru/8.2/data/spreadsheet", None, Some("mxl"))),
            "DataCompositionSettingsComposer" => {
                Some(("http://v8.1c.ru/8.1/data-composition-system/settings", Some("SettingsComposer"), None))
            }
            "Chart" => Some(("http://v8.1c.ru/8.2/data/chart", None, None)),
            "PDFDocument" => Some(("http://v8.1c.ru/8.3/data/pdf", None, Some("pdfdoc"))),
            "Planner" => Some(("http://v8.1c.ru/8.3/data/planner", None, Some("pl"))),
            "FormattedDocument" => Some(("http://v8.1c.ru/8.2/data/formatted-document", None, Some("fd"))),
            _ => None,
        };
        if let Some((ns, local, pfx)) = sp {
            return XType {
                tag: "v8:Type".into(),
                text: String::new(),
                dq: Some(Dq { ns: ns.into(), local: local.unwrap_or(name).into(), pfx: pfx.map(String::from) }),
            };
        }
    }
    let look = |k: &str| learned.get(k).or_else(|| types_table().get(k));
    // the object of an external processor or report: EDT names it `ExternalDataProcessor.X`, the Configurator dump
    // (and the platform) `ExternalDataProcessorObject.X` — with the other name the form loses its object
    for (edt, xml) in [("ExternalDataProcessor.", "ExternalDataProcessorObject."), ("ExternalReport.", "ExternalReportObject.")] {
        if let Some(rest) = name.strip_prefix(edt) {
            return XType { tag: "v8:Type".into(), text: format!("cfg:{xml}{rest}"), dq: None };
        }
    }
    if let Some(dot) = name.find('.') {
        let k = look(&format!("{}.", &name[..dot]));
        return XType {
            tag: k.and_then(|k| k["tag"].as_str()).unwrap_or("v8:Type").into(),
            text: format!("{}:{name}", k.and_then(|k| k["pfx"].as_str()).unwrap_or("cfg")),
            dq: None,
        };
    }
    if let Some(k) = look(name) {
        return XType {
            tag: k["tag"].as_str().unwrap_or("").into(),
            text: k["text"].as_str().unwrap_or("").into(),
            dq: None,
        };
    }
    XType { tag: "v8:Type".into(), text: format!("v8:{name}"), dq: None }
}

fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                *c == b'-'
            } else {
                c.is_ascii_digit() || (b'a'..=b'f').contains(c)
            }
        })
}

fn is_type_child(l: &str) -> bool {
    l == "types" || l == "typeId" || (l.ends_with("Qualifiers") && l.len() > 10 && l[..l.len() - 10].bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
}

/// Описание типа ли этот признак EDT?
pub fn is_type_node(e: &Element) -> bool {
    e.children.iter().any(|c| is_type_child(&c.local))
}

/// Описание типа EDT -> элемент XML `name` (v8:Type ..., квалификаторы).
pub fn type_nodes(learned: &Value, name: &str, e: &Element) -> F {
    let mut out = Vec::new();
    for c in e.children.iter().filter(|c| c.local == "types") {
        if is_uuid(&c.text) {
            out.push(txt_el("v8:TypeId", Some(&c.text)));
            continue;
        }
        let t = xml_type(learned, &c.text);
        let mut n = txt_el(&t.tag, Some(&t.text));
        n.dq = t.dq;
        out.push(n);
    }
    let g = |n: &str| e.kid(n);
    let t = |name: &str, v: &str| txt_el(name, Some(v));
    if let Some(num) = g("numberQualifiers") {
        out.push(el(
            "v8:NumberQualifiers",
            vec![],
            vec![
                t("v8:Digits", kt(num, "precision").unwrap_or("0")),
                t("v8:FractionDigits", kt(num, "scale").unwrap_or("0")),
                t("v8:AllowedSign", if kt(num, "nonNegative") == Some("true") { "Nonnegative" } else { "Any" }),
            ],
            None,
        ));
    }
    if let Some(s) = g("stringQualifiers") {
        out.push(el(
            "v8:StringQualifiers",
            vec![],
            vec![
                t("v8:Length", kt(s, "length").unwrap_or("0")),
                t("v8:AllowedLength", if kt(s, "fixed") == Some("true") { "Fixed" } else { "Variable" }),
            ],
            None,
        ));
    }
    if let Some(d) = g("dateQualifiers") {
        out.push(el(
            "v8:DateQualifiers",
            vec![],
            vec![t("v8:DateFractions", kt(d, "dateFractions").unwrap_or("DateTime"))],
            None,
        ));
    }
    if let Some(b) = g("binaryDataQualifiers") {
        out.push(el(
            "v8:BinaryDataQualifiers",
            vec![],
            vec![
                t("v8:Length", kt(b, "length").unwrap_or("0")),
                t("v8:AllowedLength", if kt(b, "fixed") == Some("true") { "Fixed" } else { "Variable" }),
            ],
            None,
        ));
    }
    el(name, vec![], out, None)
}

pub fn ref_back(v: &str) -> String {
    match v.find('.') {
        None => v.to_string(),
        Some(i) => {
            let p = match &v[..i] {
                "Web" => "web".to_string(),
                "Style" => "style".into(),
                "Windows" => "win".into(),
                "System" => "sys".into(),
                "Palette" => "pal".into(),
                o => o.to_lowercase(),
            };
            format!("{p}:{}", &v[i + 1..])
        }
    }
}

pub fn hex2(n: Option<&str>) -> String {
    let v: f64 = n.and_then(|s| if s.is_empty() { Some(0.0) } else { s.parse().ok() }).unwrap_or(0.0);
    format!("{:02X}", v as i64)
}

fn a(k: &str, v: impl Into<String>) -> (String, String) {
    (k.to_string(), v.into())
}

/// Цвет, шрифт, рамка, булево по ролям; None - ничего из этого.
pub fn ui_node(name: &str, e: &Element) -> Option<F> {
    let t = e.attr("type");
    match t {
        Some("core:ColorDef") => {
            return Some(el(
                name,
                vec![],
                vec![],
                Some(format!("#{}{}{}", hex2(kt(e, "red")), hex2(kt(e, "green")), hex2(kt(e, "blue")))),
            ))
        }
        Some("core:ColorRef") => return Some(el(name, vec![], vec![], Some(ref_back(kt(e, "color").unwrap_or(""))))),
        Some("core:BorderDef") => {
            return Some(el(
                name,
                vec![a("width", kt(e, "width").unwrap_or("0"))],
                vec![el(
                    "v8ui:style",
                    vec![a("xsi:type", "v8ui:ControlBorderType")],
                    vec![],
                    Some(kt(e, "style").unwrap_or("WithoutBorder").into()),
                )],
                None,
            ))
        }
        Some(t @ ("core:FontRef" | "core:FontDef" | "core:AutoFont")) => {
            let r = t == "core:FontRef";
            let g = |n: &str| kt(e, n);
            let mut at = Vec::new();
            if r {
                at.push(a("ref", ref_back(g("font").unwrap_or(""))));
            }
            if let Some(f) = g("faceName") {
                at.push(a("faceName", f));
            } else if t == "core:FontDef" {
                at.push(a("faceName", ""));
            }
            if let Some(h) = g("height") {
                at.push(a("height", h.strip_suffix(".0").unwrap_or(h)));
            } else if t == "core:FontDef" {
                at.push(a("height", "0"));
            }
            for n in ["bold", "italic", "underline", "strikeout"] {
                if let Some(v) = g(n) {
                    at.push(a(n, v));
                } else if !r && t != "core:AutoFont" {
                    at.push(a(n, "false"));
                }
            }
            let kind = if r {
                let f = g("font").unwrap_or("");
                if f.starts_with("Windows.") || f.starts_with("System.") { "WindowsFont" } else { "StyleItem" }
            } else if t == "core:AutoFont" {
                "AutoFont"
            } else {
                "Absolute"
            };
            at.push(a("kind", kind));
            if let Some(s) = g("scale") {
                at.push(a("scale", s));
            } else if !r && t != "core:AutoFont" {
                at.push(a("scale", "100"));
            }
            return Some(el(name, at, vec![], None));
        }
        _ => {}
    }
    let adjustable = if !e.children.is_empty() {
        true
    } else {
        e.text.is_empty() && matches!(e.local.as_str(), "userVisible" | "view" | "edit")
    };
    if t.is_none() && adjustable && e.children.iter().all(|c| c.local == "common" || c.local == "for") {
        let flag = |v: Option<&str>| if v == Some("true") { "true" } else { "false" };
        let mut ch = vec![txt_el("xr:Common", Some(flag(kt(e, "common"))))];
        for r in e.kids_named("for") {
            ch.push(el("xr:Value", vec![a("name", kt(r, "role").unwrap_or(""))], vec![], Some(flag(kt(r, "value")).into())));
        }
        return Some(el(name, vec![], ch, None));
    }
    None
}

/// Командный интерфейс EDT -> XML CommandInterface (None, если обе части пусты).
pub fn command_interface(e: &Element) -> Option<F> {
    let part = |src: Option<&Element>, tag: &str| -> Option<F> {
        let recs: Vec<&Element> = src.map(|s| s.kids_named("cmiFragmentRecord").collect()).unwrap_or_default();
        if recs.is_empty() {
            return None;
        }
        Some(el(
            tag,
            vec![],
            recs.iter()
                .map(|r| {
                    let mut out = vec![txt_el("Command", kt(r, "command"))];
                    out.push(txt_el("Type", Some(kt(r, "type").unwrap_or("Auto"))));
                    if let Some(cp) = r.kid("commandParameter") {
                        out.push(txt_el("Attribute", Some(kt(cp, "segments").unwrap_or(""))));
                    }
                    if let Some(g) = r.kid("group") {
                        out.push(txt_el("CommandGroup", Some(&g.text)));
                    }
                    if let Some(i) = r.kid("index") {
                        if !(r.kid("group").is_some() && i.text == "0") {
                            out.push(txt_el("Index", Some(&i.text)));
                        }
                    }
                    if let Some(uv) = r.kid("userVisible") {
                        let common = kt(uv, "common") == Some("true");
                        let roles = uv.kids_named("for").count();
                        out.push(txt_el("DefaultVisible", Some("false")));
                        if !(common && roles == 0) {
                            if let Some(v) = ui_node("Visible", uv) {
                                out.push(v);
                            }
                        }
                    }
                    el("Item", vec![], out, None)
                })
                .collect(),
            None,
        ))
    };
    let ch: Vec<F> = [part(e.kid("navigationPanel"), "NavigationPanel"), part(e.kid("commandBar"), "CommandBar")]
        .into_iter()
        .flatten()
        .collect();
    if ch.is_empty() {
        None
    } else {
        Some(el("CommandInterface", vec![], ch, None))
    }
}

fn local_items(name: &str, pres: &[&Element]) -> F {
    el(
        name,
        vec![],
        pres.iter()
            .map(|p| {
                el(
                    "v8:item",
                    vec![],
                    vec![txt_el("v8:lang", Some(kt(p, "key").unwrap_or(""))), txt_el("v8:content", Some(kt(p, "value").unwrap_or("")))],
                    None,
                )
            })
            .collect(),
        None,
    )
}

/// Значение ядра EDT -> типизированный элемент XML `name` (None, если вид неизвестен).
pub fn typed_back(name: &str, e: &Element) -> Option<F> {
    let t = e.attr("type").unwrap_or("");
    match t {
        "core:UndefinedValue" => return Some(el(name, vec![a("xsi:nil", "true")], vec![], None)),
        "core:ValueList" if e.children.is_empty() => {
            return Some(el(name, vec![a("xsi:type", "xr:ValueList")], vec![], None))
        }
        "core:FixedArrayValue" => {
            return Some(el(
                name,
                vec![a("xsi:type", "v8:FixedArray")],
                e.kids_named("values").map(|v| design_value("v8:Value", v)).collect(),
                None,
            ))
        }
        "core:SysEnumValue" => {
            let v = kt(e, "value").unwrap_or("");
            let mut it = v.split('.');
            let ty = it.next().unwrap_or("");
            let member = it.next();
            let pfx = if ty == "ComparisonType" { "ent" } else { "dcsset" };
            return Some(el(name, vec![a("xsi:type", format!("{pfx}:{ty}"))], vec![], member.map(String::from)));
        }
        "core:StandardPeriodValue" => {
            let empty = Element::default();
            let v = e.kid("value").unwrap_or(&empty);
            let mut ch = vec![el(
                "v8:variant",
                vec![a("xsi:type", "v8:StandardPeriodVariant")],
                vec![],
                Some(kt(v, "variant").unwrap_or("Custom").into()),
            )];
            for c in v.children.iter().filter(|c| c.local != "variant") {
                ch.push(el(format!("v8:{}", c.local), vec![], vec![], Some(c.text.clone())));
            }
            return Some(el(name, vec![a("xsi:type", "v8:StandardPeriod")], ch, None));
        }
        "form:AccountTypeValue" => {
            let v = kt(e, "value").filter(|v| !v.is_empty()).unwrap_or("Active");
            return Some(el(name, vec![a("xsi:type", "ent:AccountType")], vec![], Some(v.into())));
        }
        _ => {}
    }
    let x = match t {
        "core:StringValue" => Some("xs:string".to_string()),
        "core:BooleanValue" => Some("xs:boolean".into()),
        "core:NumberValue" => Some("xs:decimal".into()),
        "core:DateValue" => Some("xs:dateTime".into()),
        "core:ReferenceValue" => Some("xr:DesignTimeRef".into()),
        _ => value_types().get(t).and_then(|v| v.as_str()).map(String::from),
    }?;
    let v = kt(e, "value").map(String::from).unwrap_or_else(|| if t == "core:BooleanValue" { "false".into() } else { String::new() });
    Some(el(name, vec![a("xsi:type", x)], vec![], if v.is_empty() { None } else { Some(v) }))
}

/// Значение времени разработки: представление и типизированное значение.
fn design_value(name: &str, e: &Element) -> F {
    let v = e.kid("value").map(|inner| typed_back("Value", inner).unwrap_or_else(|| txt_el("Value", Some(&inner.text))));
    let pres: Vec<&Element> = e.kids_named("presentation").collect();
    let mut ch = vec![local_items("Presentation", &pres)];
    ch.extend(v);
    if let Some(p) = e.kids_named("picture").find(|p| p.attr("type") == Some("core:PictureRef")) {
        ch.push(el(
            "Picture",
            vec![],
            vec![
                el("xr:Ref", vec![], vec![], kt(p, "picture").map(String::from)),
                el("xr:LoadTransparent", vec![], vec![], Some("false".into())),
            ],
            None,
        ));
    }
    el(name, vec![a("xsi:type", "FormChoiceListDesTimeValue")], ch, None)
}

pub fn choice_list_back(name: &str, ns: &[&Element]) -> F {
    el(
        name,
        vec![],
        ns.iter()
            .map(|n| {
                el(
                    "xr:Item",
                    vec![],
                    vec![
                        el("xr:Presentation", vec![], vec![], None),
                        txt_el("xr:CheckState", Some(kt(n, "checkState").unwrap_or("0"))),
                        design_value("xr:Value", n),
                    ],
                    None,
                )
            })
            .collect(),
        None,
    )
}

pub fn choice_parameters_back(name: &str, ns: &[&Element]) -> F {
    el(
        name,
        vec![],
        ns.iter()
            .map(|n| {
                let val = n.kid("value").map(|v| match v.attr("type") {
                    Some("form:FormChoiceListDesTimeValue") => design_value("app:value", v),
                    Some("core:UndefinedValue") => el("app:value", vec![a("xsi:nil", "true")], vec![], None),
                    _ => {
                        let wrap = Element { local: "x".into(), children: vec![v.clone()], ..Default::default() };
                        design_value("app:value", &wrap)
                    }
                });
                el("app:item", vec![a("name", kt(n, "name").unwrap_or(""))], val.into_iter().collect(), None)
            })
            .collect(),
        None,
    )
}
