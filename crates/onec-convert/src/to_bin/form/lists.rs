//! Настройки динамического списка формы (перенос v8-form-build.js: dynamicListSettings, listSettingsPart,
//! expandEmptyDataParameters, dynamicListServerState, encodeServerState).
use super::cells::*;
use super::ctx::Ctx;
use super::data::t;
use super::props::tk;
use crate::to_bin::brace::B;
use crate::tree::parse::{Attr, Element};
use base64::Engine;
use regex::Regex;
use std::sync::LazyLock;

const NIL: &str = "00000000-0000-0000-0000-000000000000";
const LIST_GROUP_SETTING_ID: &str = "911b6018-f537-43e8-a417-da56b22f9aec";
const LIST_GROUP_ITEMS_TYPE: &str = "e2e2f2e9-e309-4212-9c70-3ab32dd93b4d";
/// (элемент, свойство, корень, тип, id настройки по умолчанию)
const LIST_SETTINGS_PARTS: [(&str, &str, &str, &str, Option<&str>); 4] = [
    ("filter", "Filter", "Filter", "f6841c6b-6c71-4c82-ae9e-d08b49db326c", Some("dfcece9d-5077-440b-b6b3-45a5cb4538eb")),
    ("dataParameters", "DataParameters", "DataParameterValues", "6217eee1-6289-49d2-9315-d87888cd2d62", None),
    ("order", "Order", "Order", "11743ff3-2db3-4cfc-9404-90ed8209437f", Some("88619765-ccb3-46c6-ac52-38e9c992ebd4")),
    ("conditionalAppearance", "Appearance", "ConditionalAppearance", "93de27ad-a2d8-4b10-a82b-483c9b0648fe", Some("b75fecce-942b-4aed-abc9-e6a02e460fb3")),
];
const NS_DCSSET: &str = "http://v8.1c.ru/8.1/data-composition-system/settings";
const NS_DCSCOR: &str = "http://v8.1c.ru/8.1/data-composition-system/core";
const NS_V8UI: &str = "http://v8.1c.ru/8.1/data/ui";
const LIST_SETTINGS_NS: [(&str, &str); 12] = [
    ("dcsset", NS_DCSSET),
    ("dcscor", NS_DCSCOR),
    ("xs", "http://www.w3.org/2001/XMLSchema"),
    ("xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    ("v8", "http://v8.1c.ru/8.1/data/core"),
    ("v8ui", NS_V8UI),
    ("ent", "http://v8.1c.ru/8.1/data/enterprise"),
    ("style", "http://v8.1c.ru/8.1/data/ui/style"),
    ("sys", "http://v8.1c.ru/8.1/data/ui/fonts/system"),
    ("web", "http://v8.1c.ru/8.1/data/ui/colors/web"),
    ("win", "http://v8.1c.ru/8.1/data/ui/colors/windows"),
    ("pal", "http://v8.1c.ru/8.1/data/ui/colors/palette"),
];
/// The Russian name of a standard field named in English (`Ref` → `Ссылка`).
pub fn std_russian(name: &str) -> Option<String> {
    if name == "DataVersion" {
        return Some("ВерсияДанных".into());
    }
    super::data::t("STD_FIELD_NAMES").as_object().and_then(|m| m.iter().find(|(_, v)| v.as_str() == Some(name))).map(|(k, _)| k.clone())
}
fn dynamic_list_path(n: &str) -> Option<&'static str> {
    Some(match n {
        "Order" => "-1",
        "Filter" => "-2",
        "Group" => "-3",
        "Parameters" => "-5",
        "SettingsComposer" => "-6",
        _ => return None,
    })
}

/// Упорядоченный словарь, как объект JS (новый ключ в конец, прежний на своём месте).
#[derive(Clone, Default)]
pub struct OMap(pub Vec<(String, String)>);
/// Declares a namespace: (declared prefixes, declarations text, prefix, namespace).
type DeclareFn<'a> = dyn FnMut(&mut OMap, &mut String, &str, Option<&str>) + 'a;
impl OMap {
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
    }
    pub fn set(&mut self, k: &str, v: &str) {
        match self.0.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 = v.into(),
            None => self.0.push((k.into(), v.into())),
        }
    }
    pub fn extend_attrs(&mut self, attrs: &[Attr]) {
        for a in attrs {
            self.set(&a.name, &a.value);
        }
    }
}
fn omap(attrs: &[Attr]) -> OMap {
    let mut m = OMap::default();
    m.extend_attrs(attrs);
    m
}

pub fn escape_xml(v: &str, attribute: bool) -> String {
    let e = v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    if attribute { e.replace('"', "&quot;") } else { e }
}
fn b64s(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}
fn local_of(name: &str) -> &str {
    name.find(':').map_or(name, |i| &name[i + 1..])
}
fn prefix_of(name: &str) -> &str {
    name.find(':').map_or("", |i| &name[..i])
}
fn stored_style_reference(value: &str, ctx: &Ctx) -> String {
    if let Some(n) = value.strip_prefix("style:") {
        if let Some(id) = ctx.opts.style_id.as_ref().and_then(|f| f(n)) {
            return format!("0:{id}");
        }
    }
    value.to_string()
}
fn node(name: &str, attrs: Vec<(&str, &str)>, text: &str, children: Vec<Element>) -> Element {
    Element {
        name: name.into(),
        local: local_of(name).into(),
        attrs: attrs
            .into_iter()
            .map(|(n, v)| Attr { name: n.into(), local: local_of(n).into(), ns: String::new(), value: v.into() })
            .collect(),
        children,
        text: text.into(),
        ..Default::default()
    }
}
fn attr_of<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
}

pub fn encode_server_state(body: &str) -> Vec<u8> {
    let data = &body.as_bytes()[2..];
    let mut bytes = vec![0x41u8, 0xc1, 0x9a, 2, 0xef, 0xbb];
    for chunk in data.chunks(32768) {
        if chunk.len() < 256 {
            bytes.extend([0x9a, chunk.len() as u8]);
        } else {
            bytes.extend([0x9b, (chunk.len() & 255) as u8, (chunk.len() >> 8) as u8]);
        }
        bytes.extend_from_slice(chunk);
    }
    bytes.extend([32, 32]);
    bytes
}

fn xmlns(prefix: &str, uri: &str) -> String {
    format!(" xmlns{}=\"{}\"", if prefix.is_empty() { String::new() } else { format!(":{prefix}") }, escape_xml(uri, true))
}
fn add_declarations(scope: &mut OMap, attrs: &OMap) {
    for (k, v) in &attrs.0 {
        if let Some(p) = k.strip_prefix("xmlns:") {
            scope.set(p, v);
        }
    }
}

struct Writer<'c, 'a> {
    ctx: &'c Ctx<'a>,
}
impl Writer<'_, '_> {
    fn write(&self, n: &Element, depth: usize, inherited: &OMap, current: &OMap) -> String {
        static VALUE_PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([\w.-]+):[\w.\p{L}-]+$").unwrap());
        let nattrs = omap(&n.attrs);
        let mut scope = inherited.clone();
        add_declarations(&mut scope, &nattrs);
        if let Some(x) = nattrs.get("xmlns") {
            scope.set("", x);
        }
        let mut declared = current.clone();
        let mut declarations = String::new();
        let mut declare = |declared: &mut OMap, declarations: &mut String, prefix: &str, uri: Option<&str>| {
            let Some(uri) = uri.filter(|u| !u.is_empty()) else { return };
            if declared.get(prefix) == Some(uri) {
                return;
            }
            declared.set(prefix, uri);
            declarations.push_str(&xmlns(prefix, uri));
        };
        let prefix = prefix_of(&n.name);
        let mut name = n.name.as_str();
        let uri = scope.get(prefix).map(String::from);
        if prefix.is_empty()
            || uri.as_deref() == Some(NS_DCSCOR)
            || (uri.as_deref() == Some(NS_DCSSET) && declared.get("") != Some(NS_DCSCOR))
        {
            declare(&mut declared, &mut declarations, "", Some(uri.as_deref().unwrap_or(NS_DCSSET)));
            name = n.local.as_str();
        } else {
            declare(&mut declared, &mut declarations, prefix, uri.as_deref());
        }
        let qtype = nattrs.get("xsi:type").unwrap_or("").to_string();
        let mut value = n.text.clone();
        let is_ui = scope.get(prefix_of(&qtype)) == Some(NS_V8UI);
        let color = is_ui && qtype.ends_with(":Color");
        let font = is_ui && qtype.ends_with(":Font");
        if color {
            value = stored_style_reference(&value, self.ctx);
        }
        let declare_value_prefix = |declared: &mut OMap, declarations: &mut String, v: &str, declare: &mut DeclareFn<'_>| {
            if let Some(m) = VALUE_PREFIX.captures(v) {
                declare(declared, declarations, &m[1], scope.get(&m[1]));
            }
        };
        if n.children.is_empty() {
            declare_value_prefix(&mut declared, &mut declarations, &value, &mut declare);
        }
        let empty_picture = n.children.is_empty()
            && value.is_empty()
            && qtype.ends_with(":Picture")
            && scope.get(prefix_of(&qtype)) == Some("http://v8.1c.ru/8.3/xcf/readable");
        let ui_prefix = format!("d{}p1", depth + 1);
        if empty_picture {
            declare(&mut declared, &mut declarations, &ui_prefix, Some(NS_V8UI));
        }
        let mut attrs = String::new();
        for (key, val) in &nattrs.0 {
            if key == "xmlns" || key.starts_with("xmlns:") {
                continue;
            }
            let ns = prefix_of(key);
            if key == "xsi:type" && empty_picture {
                if !ns.is_empty() {
                    declare(&mut declared, &mut declarations, ns, scope.get(ns));
                }
                attrs.push_str(&format!(" {key}=\"{ui_prefix}:Picture\""));
                continue;
            }
            if !ns.is_empty() {
                declare(&mut declared, &mut declarations, ns, scope.get(ns));
            }
            let mut val = val.clone();
            if key == "ref" && font && nattrs.get("kind") == Some("StyleItem") {
                val = stored_style_reference(&val, self.ctx);
            }
            if key == "xsi:type" && declared.get("") == Some(NS_DCSSET) && scope.get(prefix_of(&val)) == declared.get("") {
                val = val[val.find(':').map_or(0, |i| i + 1)..].to_string();
            } else if key == "xsi:type" || key == "ref" {
                declare_value_prefix(&mut declared, &mut declarations, &val, &mut declare);
            }
            attrs.push_str(&format!(" {key}=\"{}\"", escape_xml(&val, true)));
        }
        let pad = "\t".repeat(depth);
        let opening = format!("{pad}<{name}{declarations}{attrs}");
        if n.children.is_empty() {
            return if !value.is_empty() { format!("{opening}>{}</{name}>", escape_xml(&value, false)) } else { format!("{opening}/>") };
        }
        let kids: Vec<String> = n.children.iter().map(|c| self.write(c, depth + 1, &scope, &declared)).collect();
        format!("{opening}>\r\n{}\r\n{pad}</{name}>", kids.join("\r\n"))
    }
}

/// Часть настроек списка (отбор, порядок, оформление, параметры) документом XML в base64.
pub fn list_settings_part(part: Option<&Element>, tag: &str, ty: &str, default_id: Option<&str>, ctx: &Ctx, parent_scope: &OMap) -> Option<B> {
    let part = part?;
    if let Some(d) = default_id {
        if part.children.len() == 2 && text(Some(part), "viewMode") == "Normal" && text(Some(part), "userSettingID") == d {
            return None;
        }
    }
    let mut root_scope = OMap::default();
    root_scope.set("", NS_DCSSET);
    for (k, v) in LIST_SETTINGS_NS {
        root_scope.set(k, v);
    }
    let mut merged = parent_scope.clone();
    merged.extend_attrs(&part.attrs);
    add_declarations(&mut root_scope, &merged);
    let mut root_ns = OMap::default();
    root_ns.set("", NS_DCSSET);
    root_ns.set("xs", "http://www.w3.org/2001/XMLSchema");
    root_ns.set("xsi", "http://www.w3.org/2001/XMLSchema-instance");
    let root = format!("<{tag}{}", root_ns.0.iter().map(|(k, v)| xmlns(k, v)).collect::<String>());
    let mut lines = vec!["\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string()];
    if part.children.is_empty() {
        lines.push(format!("{root}/>"));
    } else {
        lines.push(format!("{root}>"));
        let w = Writer { ctx };
        for c in &part.children {
            lines.push(w.write(c, 1, &root_scope, &root_ns));
        }
        lines.push(format!("</{tag}>"));
    }
    Some(B::L(vec![super::cells::fs("#"), tk(ty), B::B64(b64s(lines.join("\r\n").as_bytes()))]))
}

fn expand_empty_data_parameters(part: Option<&Element>, settings: &Element) -> Option<Element> {
    let part = part?;
    if !part.children.is_empty() {
        return Some(part.clone());
    }
    static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cfg:\w+Ref\.[^<]+$").unwrap());
    let entries: Vec<Element> = settings
        .kids_named("Parameter")
        .filter_map(|p| {
            let types: Vec<&Element> = p.kid("valueType").map(|v| v.children.iter().collect()).unwrap_or_default();
            let name = text(Some(p), "name");
            if name.is_empty() || types.len() != 1 || types[0].local != "Type" || !REF.is_match(&text(Some(types[0]), "")) || text(Some(p), "valueListAllowed") == "true" {
                return None;
            }
            Some(node(
                "dcscor:item",
                vec![("xsi:type", "dcsset:SettingsParameterValue")],
                "",
                vec![node("dcscor:use", vec![], "false", vec![]), node("dcscor:parameter", vec![], &name, vec![]), node("dcscor:value", vec![("xsi:nil", "true")], "", vec![])],
            ))
        })
        .collect();
    let mut out = part.clone();
    if !entries.is_empty() {
        out.children = entries;
    }
    Some(out)
}

fn server_state(attr: &Element, settings: &Element, ctx: &Ctx) -> Option<B> {
    let fields: Vec<&Element> = settings.kids_named("Field").collect();
    let calculated: Vec<&Element> = settings.kids_named("CalculatedField").collect();
    let parameters: Vec<&Element> = settings.kids_named("Parameter").collect();
    if fields.is_empty() && calculated.is_empty() && parameters.is_empty() {
        return None;
    }
    const SCHEMA: &str = "http://v8.1c.ru/8.1/data-composition-system/schema";
    let mut scope = OMap::default();
    scope.set("xmlns:xs", "http://www.w3.org/2001/XMLSchema");
    scope.set("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance");
    scope.set("xmlns:dcssch", SCHEMA);
    scope.set("xmlns:v8", "http://v8.1c.ru/8.1/data/core");
    scope.set("xmlns:cfg", "http://v8.1c.ru/8.1/data/enterprise/current-config");
    for (k, v) in &ctx.attribute_scope.0 {
        scope.set(k, v);
    }
    scope.extend_attrs(&attr.attrs);
    scope.extend_attrs(&settings.attrs);
    fn xml(n: &Element, depth: usize, tag: Option<&str>, extra: &[(&str, &str)], inherited: &OMap, ctx: &Ctx) -> String {
        let pad = "\t".repeat(depth);
        let name = tag.unwrap_or(&n.name);
        let mut attrs = omap(&n.attrs);
        for (k, v) in extra {
            attrs.set(k, v);
        }
        let mut namespaces = inherited.clone();
        for (k, v) in &attrs.0 {
            namespaces.set(k, v);
        }
        let open = format!("{pad}<{name}{}", attrs.0.iter().map(|(k, v)| format!(" {k}=\"{}\"", escape_xml(v, true))).collect::<String>());
        if n.children.is_empty() {
            static COLOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([^:]+):Color$").unwrap());
            let mut value = n.text.clone();
            if let Some(m) = COLOR.captures(attrs.get("xsi:type").unwrap_or("")) {
                if !value.is_empty() && namespaces.get(&format!("xmlns:{}", &m[1])) == Some(NS_V8UI) {
                    value = stored_style_reference(&value, ctx);
                }
            }
            return if !value.is_empty() { format!("{open}>{}</{name}>", escape_xml(&value, true)) } else { format!("{open}/>") };
        }
        let kids: Vec<String> = n.children.iter().map(|k| xml(k, depth + 1, None, &[], &namespaces, ctx)).collect();
        format!("{open}>\r\n{}\r\n{pad}</{name}>", kids.join("\r\n"))
    }
    let type_node = |n: &Element, root: bool| -> Element {
        fn go(n: &Element, root: bool, ctx: &Ctx) -> Element {
            let name = text(Some(n), "");
            let mut id = None;
            if n.local == "Type" || n.local == "TypeSet" {
                id = ctx.opts.type_id.as_ref().and_then(|f| f(&name));
            }
            if id.is_none() && n.local == "TypeSet" {
                id = t("TYPE_SETS").as_object().and_then(|o| o.iter().find(|(_, v)| v.as_str() == Some(name.as_str())).map(|(k, _)| k.clone()));
            }
            let mut out = n.clone();
            out.name = if id.is_some() { "TypeId".into() } else { n.local.clone() };
            if let Some(id) = id {
                out.text = id;
            }
            if root {
                let mut a = omap(&n.attrs);
                a.set("xmlns", "http://v8.1c.ru/8.1/data/core");
                out.attrs = a.0.iter().map(|(k, v)| Attr { name: k.clone(), local: local_of(k).into(), ns: String::new(), value: v.clone() }).collect();
            }
            out.children = n.children.iter().map(|c| go(c, false, ctx)).collect();
            out
        }
        go(n, root, ctx)
    };
    fn schema_inherited(n: &mut Element) {
        for k in n.children.iter_mut() {
            if k.local.is_empty() || k.name.contains(':') || attr_of(k, "xmlns").is_some() {
                continue;
            }
            k.name = format!("dcssch:{}", k.local);
            schema_inherited(k);
        }
    }
    let schema_children = |n: &Element| -> Element {
        let mut out = n.clone();
        out.children = n
            .children
            .iter()
            .map(|c| {
                let mut named = c.clone();
                named.attrs.retain(|a| !(a.name == "xmlns" && a.value == SCHEMA));
                named.name = format!("dcssch:{}", c.local);
                if c.local != "valueType" {
                    schema_inherited(&mut named);
                    named
                } else {
                    named.children = c.children.iter().map(|ty| type_node(ty, true)).collect();
                    named
                }
            })
            .collect();
        out
    };
    let declarations: String = scope.0.iter().filter(|(k, _)| k.starts_with("xmlns:")).map(|(k, v)| format!(" {k}=\"{}\"", escape_xml(v, true))).collect();
    let mut parts: Vec<String> = fields.iter().map(|n| xml(&schema_children(n), 1, None, &[], &scope, ctx)).collect();
    parts.extend(calculated.iter().map(|n| xml(&schema_children(n), 1, Some("ExpressionField"), &[("xsi:type", "dcssch:CalculatedField")], &scope, ctx)));
    parts.extend(parameters.iter().map(|n| xml(&schema_children(n), 1, Some("Parameter"), &[("xsi:type", "dcssch:Parameter")], &scope, ctx)));
    let body = format!(
        "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<UniversalListServerOnlyState xmlns=\"\"{declarations}>\r\n{}\r\n</UniversalListServerOnlyState>",
        parts.join("\r\n")
    );
    Some(B::L(vec![super::cells::fs("S"), super::cells::fs(b64s(&encode_server_state(&body)))]))
}

fn virtual_category(kind: &str, v: &str) -> Option<&'static str> {
    Some(match (kind, v) {
        ("AccumulationRegister", "Balance") => "3",
        ("AccumulationRegister", "Turnovers") => "4",
        ("InformationRegister", "SliceFirst") => "2",
        ("InformationRegister", "SliceLast") => "3",
        ("AccountingRegister", "RecordsWithExtDimensions") => "3",
        ("AccountingRegister", "Balance") => "4",
        ("Task", "TasksByExecutive") => "2",
        _ => return None,
    })
}

/// Набор свойств динамического списка (запрос, основная таблица, поля, настройки, состояние сервера).
pub fn dynamic_list_settings(attr: &Element, settings: &Element, list_name: &str, ctx: &mut Ctx) -> Option<B> {
    let manual = text(Some(settings), "ManualQuery");
    let dynamic = text(Some(settings), "DynamicDataRead");
    let main = text(Some(settings), "MainTable");
    let mut category: Option<String> = Some(if main.is_empty() { "0" } else { "1" }.into());
    let mut table: Option<String> = Some(NIL.into());
    let aname = attr_of(attr, "name").unwrap_or("").to_string();
    let owner = format!("Реквизит {aname}");
    if !main.is_empty() {
        static RAW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+):([0-9a-f-]{36})$").unwrap());
        if let Some(r) = RAW.captures(&main) {
            category = Some(r[1].into());
            table = Some(r[2].into());
        } else {
            let parts: Vec<&str> = main.split('.').collect();
            let external = parts[0] == "ExternalDataSource";
            if !external && parts.len() == 3 {
                category = virtual_category(parts[0], parts[2]).map(String::from);
            }
            let key = if external { main.clone() } else { parts[..2.min(parts.len())].join(".") };
            table = ctx.opts.ref_id.as_ref().and_then(|f| f(&key));
        }
    }
    let tf = |v: &str| v == "true" || v == "false";
    let (Some(category), Some(table)) = (category, table) else {
        ctx.note(format!("{owner}.Settings: не распознана основная таблица или режим запроса {main}"));
        return None;
    };
    if category.is_empty() || !tf(&manual) || !tf(&dynamic) {
        ctx.note(format!("{owner}.Settings: не распознана основная таблица или режим запроса {main}"));
        return None;
    }
    let mut out: Vec<B> = vec![tk("0"), tk("0")];
    let put = |out: &mut Vec<B>, n: &str, v: B| {
        out.push(super::cells::fs(n));
        out.push(v);
    };
    let boolv = |v: bool| B::L(vec![super::cells::fs("B"), tk(if v { "1" } else { "0" })]);
    let num = |v: &str| B::L(vec![super::cells::fs("N"), tk(v)]);
    let string = |v: &str| B::L(vec![super::cells::fs("S"), super::cells::fs(v)]);
    let query = settings.kid("QueryText");
    put(&mut out, "QueryText", string(query.map(|q| q.text.as_str()).unwrap_or("")));
    put(&mut out, "MainTable", B::L(vec![super::cells::fs("#"), tk("fc01b5df-97fe-449b-83d4-218a090e681e"), tk(table)]));
    put(&mut out, "MainTableCategory", num(&category));
    let key_names: Vec<String> = settings.kids_named("KeyField").map(|k| text(Some(k), "")).collect();
    let kt = match text(Some(settings), "KeyType").as_str() {
        "FieldValue" => "1",
        "RowKey" => "2",
        "RowNumber" => "3",
        _ => "0",
    };
    put(&mut out, "KeyType", num(kt));
    let mut kf = vec![tk(key_names.len().to_string())];
    kf.extend(key_names.iter().map(|n| string(n)));
    put(&mut out, "KeyFields", B::L(vec![super::cells::fs("#"), tk("51e7a0d2-530b-11d4-b98a-008048da3034"), B::L(kf)]));
    put(&mut out, "DynamicalDataSelection", boolv(dynamic == "false"));
    put(&mut out, "AutoFillAvailableFields", boolv(text(Some(settings), "AutoFillAvailableFields") != "false"));
    put(&mut out, "ManualQuery", boolv(manual == "true"));
    let prefix = format!("{aname}.");
    let mut required: Vec<String> = Vec::new();
    let mut declared_fields: Vec<String> = Vec::new();
    {
        let fields = ctx.dynamic_lists.get_mut(list_name).unwrap();
        for el in settings.kids_named("Field").chain(settings.kids_named("CalculatedField")) {
            let name = text(Some(el), "dataPath");
            if !name.is_empty() {
                fields.field_id(&name);
                if el.local == "Field" {
                    declared_fields.push(name);
                }
            }
        }
    }
    let always: Vec<String> = attr.kid("UseAlways").map(|u| u.kids_named("Field").map(|e| text(Some(e), "")).collect()).unwrap_or_default();
    let active: Vec<String> = always.iter().filter(|e| !e.starts_with('~')).map(|e| e.split('~').next().unwrap_or("").to_string()).collect();
    let mut displaced: Vec<(String, Vec<String>)> = Vec::new();
    let borrowed = ctx.opts.borrowed;
    for entry in &always {
        let value = entry.strip_prefix('~').unwrap_or(entry).to_string();
        let names: Vec<String> = if let Some(rest) = value.strip_prefix(&prefix) {
            rest.split(&format!("~{prefix}")).map(String::from).collect()
        } else {
            vec![]
        };
        if names.first().is_none_or(|n| n.is_empty()) || names.len() > 2 || (names.len() == 2 && names[1].is_empty()) {
            ctx.note(format!("{owner}.UseAlways: {value}"));
            continue;
        }
        let saved_only = borrowed && manual == "true" && declared_fields.contains(&names[0]);
        let fields = ctx.dynamic_lists.get_mut(list_name).unwrap();
        if *entry != value
            && (active.contains(&format!("{prefix}{}", names[0])) || (names.len() == 1 && saved_only))
            && names[0] != "DefaultPicture"
            && dynamic_list_path(&names[0]).is_none()
        {
            if names.len() > 1 && !fields.aliases.iter().any(|(k, _)| *k == names[0]) {
                fields.set_alias(&names[0], &names[1]);
            }
            match displaced.iter_mut().find(|(k, _)| *k == value) {
                Some(d) => d.1 = names.clone(),
                None => displaced.push((value.clone(), names.clone())),
            }
            continue;
        }
        let member = if names.len() == 1 && !fields.has(&names[0]) { dynamic_list_path(&names[0]).map(String::from) } else { None };
        required.push(member.unwrap_or_else(|| fields.field_id(&names[0])));
        if names.len() > 1 {
            fields.set_alias(&names[0], &names[1]);
        } else if names[0] == "LineNumber" && manual == "true" && dynamic == "true" && *entry == value {
            fields.set_alias(&names[0], "НомерСтроки");
        }
    }
    let mut index = 0usize;
    let write_field = |out: &mut Vec<B>, index: &mut usize, id: &str, name: &str, secondary: Option<&str>| {
        put(out, &format!("FieldsMapItemId{index}"), num(id));
        put(out, &format!("FieldsMapItemName{index}"), string(name));
        if let Some(s) = secondary.filter(|s| !s.is_empty()) {
            put(out, &format!("FieldsMapItemSecondaryName{index}"), string(s));
        }
        put(out, &format!("FiledsMapItemId{index}"), num(id));
        put(out, &format!("FiledsMapItemName{index}"), string(name));
        *index += 1;
    };
    let fields = ctx.dynamic_lists.get(list_name).unwrap().clone();
    for (name, id) in &fields.ids {
        let mut sec = fields.aliases.iter().find(|(k, _)| k == name).map(|(_, v)| v.to_string());
        // a manual query's standard field keeps its Russian name: the list then finds it in the query
        if sec.is_none() && manual == "true" && !ctx.tilde_paths.contains(&format!("{aname}.{name}")) {
            sec = std_russian(name);
        }
        write_field(&mut out, &mut index, id, name, sec.as_deref());
    }
    for (_, names) in &displaced {
        let id = match &fields.detached {
            None => (index + 1).to_string(),
            Some(_) => {
                let f = ctx.dynamic_lists.get_mut(list_name).unwrap();
                let d = f.detached.clone().unwrap();
                loop {
                    let id = f.next_field_id.to_string();
                    f.next_field_id += 1;
                    if id != "10000000" && !d.contains(&id) {
                        break id;
                    }
                }
            }
        };
        write_field(&mut out, &mut index, &id, &names[0], names.get(1).map(String::as_str));
        required.push(id);
    }
    // 8.3.25 stores the secondary names of the fields map as not loaded
    put(&mut out, "FieldsMapSecondaryNamesLoaded", boolv(!(ctx.opts.format == "83" && ctx.opts.release <= 25)));
    for (i, id) in required.iter().enumerate() {
        put(&mut out, &format!("ReqMapFieldId{i}"), num(id));
    }
    put(&mut out, "AutoSaveUserSettings", boolv(text(Some(settings), "AutoSaveUserSettings") != "false"));
    for el in &settings.children {
        if ![
            "ManualQuery", "DynamicDataRead", "MainTable", "QueryText", "AutoFillAvailableFields", "AutoSaveUserSettings",
            "GetInvisibleFieldPresentations", "ListSettings", "Field", "CalculatedField", "Parameter", "KeyType", "KeyField",
        ]
        .contains(&el.local.as_str())
        {
            ctx.note(format!("{owner}.Settings.{} не переводится", el.local));
        }
    }
    let list_settings = settings.kid("ListSettings");
    let mut list_scope = ctx.attribute_scope.clone();
    list_scope.extend_attrs(&attr.attrs);
    list_scope.extend_attrs(&settings.attrs);
    if let Some(ls) = list_settings {
        list_scope.extend_attrs(&ls.attrs);
    }
    let empty_part = Element::default();
    let mut part_values: Vec<(&str, B)> = Vec::new();
    for (el, nm, root, ty, def) in LIST_SETTINGS_PARTS {
        let mut source: Option<Element> = list_settings.and_then(|ls| ls.kid(el)).cloned();
        if source.is_none() && list_settings.is_some() && def.is_some() {
            source = Some(empty_part.clone());
        }
        if el == "dataParameters" {
            source = expand_empty_data_parameters(source.as_ref(), settings);
        }
        if let Some(v) = list_settings_part(source.as_ref(), root, ty, def, ctx, &list_scope) {
            part_values.push((nm, v));
        }
    }
    let pv = |n: &str| part_values.iter().find(|(k, _)| *k == n).map(|(_, v)| v.clone());
    if let Some(v) = pv("Filter") {
        put(&mut out, "Filter", v);
    }
    if let Some(v) = pv("Order") {
        put(&mut out, "Order", v);
    }
    if let Some(ls) = list_settings {
        static GROUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|:)StructureItemGroup$").unwrap());
        let is_group = |e: &Element| GROUP.is_match(attr_of(e, "xsi:type").unwrap_or(""));
        let groups: Vec<&Element> = ls.kids_named("item").collect();
        let group = if groups.len() == 1 { Some(groups[0]) } else { None };
        let mut group_items: Option<Element> =
            group.filter(|g| is_group(g) && g.children.len() == 1).and_then(|g| g.kid("groupItems")).cloned();
        if let Some(g0) = group {
            if group_items.is_none() && is_group(g0) {
                let mut flat: Option<Vec<Element>> = Some(vec![]);
                let mut first: Option<&Element> = None;
                let mut g = Some(g0);
                while let Some(cur) = g {
                    let gi = cur.kid("groupItems");
                    let inner: Vec<&Element> = cur.kids_named("item").collect();
                    if gi.is_none() || cur.children.len() != 1 + inner.len() || inner.len() > 1 {
                        flat = None;
                        break;
                    }
                    first = first.or(gi);
                    flat.as_mut().unwrap().extend(gi.unwrap().kids_named("item").cloned());
                    g = if let Some(i0) = inner.first() {
                        if is_group(i0) {
                            Some(*i0)
                        } else {
                            flat = None;
                            None
                        }
                    } else {
                        None
                    };
                    if flat.is_none() {
                        break;
                    }
                }
                if let (Some(flat), Some(first)) = (flat, first) {
                    let mut gi = first.clone();
                    gi.children = flat;
                    group_items = Some(gi);
                }
            }
        }
        let view = text(Some(ls), "itemsViewMode");
        let group_id = text(Some(ls), "itemsUserSettingID");
        let presentation = ls.kid("itemsUserSettingPresentation");
        if !view.is_empty() && view != "Normal" {
            ctx.note(format!("{owner}.Settings.ListSettings.itemsViewMode: {view}"));
        }
        if group_items.is_some() || presentation.is_some() || view != "Normal" || group_id != LIST_GROUP_SETTING_ID {
            put(&mut out, "GroupSelectedSettingId", string(&group_id));
            put(&mut out, "GroupSelectedSettingViewMode", num(if view == "Normal" { "0" } else { "1" }));
            let gp = list_settings_part(Some(group_items.as_ref().unwrap_or(&empty_part)), "GroupItems", LIST_GROUP_ITEMS_TYPE, None, ctx, &list_scope);
            put(&mut out, "Group", gp.unwrap());
            let localized: Vec<&Element> = presentation.map(|p| p.kids_named("item").collect()).unwrap_or_default();
            let mut labels = vec![tk(localized.len().to_string())];
            for it in localized {
                labels.push(super::cells::fs(text(Some(it), "lang")));
                labels.push(super::cells::fs(it.kid("content").map(|c| c.text.clone()).unwrap_or_default()));
            }
            put(&mut out, "GroupSelectedSettingPresentation", B::L(vec![super::cells::fs("#"), tk("87024738-fc2a-4436-ada1-df79d395c424"), B::L(labels)]));
        }
        let grouped = group_items.is_some();
        for el in &ls.children {
            let is_pres = presentation.is_some_and(|p| std::ptr::eq(p, el));
            let is_grp = group.is_some_and(|g| std::ptr::eq(g, el)) && grouped;
            if el.local == "itemsViewMode" || el.local == "itemsUserSettingID" || is_pres || is_grp || LIST_SETTINGS_PARTS.iter().any(|p| p.0 == el.local) {
                continue;
            }
            ctx.note(format!("{owner}.Settings.ListSettings.{} не переводится", el.local));
        }
    }
    if let Some(v) = pv("Appearance") {
        put(&mut out, "Appearance", v);
    }
    put(&mut out, "GetInvisibleFieldPresentations", boolv(text(Some(settings), "GetInvisibleFieldPresentations") != "false"));
    if let Some(state) = server_state(attr, settings, ctx) {
        put(&mut out, "ServerState", state);
        ctx.has_dynamic_list_server_state = true;
    } else if ctx.opts.format == "85" {
        // 8.5 writes the empty state in every list
        let body = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<UniversalListServerOnlyState xmlns=\"\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"/>";
        put(&mut out, "ServerState", B::L(vec![super::cells::fs("S"), super::cells::fs(b64s(&encode_server_state(body)))]));
    }
    if let Some(v) = pv("DataParameters") {
        put(&mut out, "DataParameters", v);
    }
    out[1] = tk(((out.len() - 2) / 2).to_string());
    Some(B::L(out))
}
