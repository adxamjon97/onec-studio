//! A data composition schema template (Template.xml) → its stored stream
//! (v8conv web/v8-build.js dcsStream with encodeDcsReferences): a header (0, the number of
//! variants, the length of the schema's document and of each variant's), the schema, each
//! variant's settings, the schema's templates.
use crate::tree::parse::{self, Attr, Element};
use base64::Engine;
use std::collections::HashMap;

/// A lookup by name.
pub type Lookup<'a, T> = &'a dyn Fn(&str) -> Option<T>;

/// What the stored schema refers to by id instead of by name.
#[derive(Default)]
pub struct DcsRefs<'a> {
    /// a configuration type name (CatalogRef.X) → its id
    pub types: Option<&'a HashMap<String, String>>,
    pub style_id: Option<Lookup<'a, String>>,
    pub common_picture_id: Option<Lookup<'a, String>>,
    /// the picture file beside the schema (Ext/Template/<abs>)
    pub picture_file: Option<Lookup<'a, Vec<u8>>>,
    pub v85: bool,
    /// write the documents as the platform's own serializer does (ibcmd 8.3.25 re-serializes the schema
    /// it imports): namespaces declared where first needed, generated prefixes d<depth>p<n>
    pub xdto: bool,
}

const DCS_NS: &str = " xmlns:dcscom=\"http://v8.1c.ru/8.1/data-composition-system/common\" xmlns:dcscor=\"http://v8.1c.ru/8.1/data-composition-system/core\" xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\" xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:v8ui=\"http://v8.1c.ru/8.1/data/ui\"";
const XS_NS: &str = " xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"";
const READABLE: &str = "http://v8.1c.ru/8.3/xcf/readable";

fn is_template(tag: &str) -> bool {
    matches!(tag, "template" | "groupTemplate" | "groupHeaderTemplate" | "fieldTemplate" | "totalFieldsTemplate")
}

fn get<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
}
fn set(el: &mut Element, name: &str, value: &str) {
    match el.attrs.iter_mut().find(|a| a.name == name) {
        Some(a) => a.value = value.to_string(),
        None => el.attrs.push(Attr { name: name.into(), local: name.rsplit(':').next().unwrap_or(name).into(), ns: String::new(), value: value.into() }),
    }
}
fn remove(el: &mut Element, name: &str) {
    el.attrs.retain(|a| a.name != name);
}
fn kid<'a>(el: &'a Element, tag: &str) -> Option<&'a Element> {
    el.children.iter().find(|k| k.local == tag)
}
fn text_of(el: &Element, tag: &str) -> String {
    kid(el, tag).map(|k| k.text.trim().to_string()).unwrap_or_default()
}

fn esc_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn esc_attr(s: &str) -> String {
    esc_text(s).replace('"', "&quot;")
}

/// An element back to XML: a leaf keeps its text, an element with children only its children.
pub fn xml_of(el: &Element, depth: usize, rename: Option<&str>, extra: &str) -> String {
    let pad = "\t".repeat(depth);
    let name = rename.unwrap_or(&el.name);
    let mut a = extra.to_string();
    for at in &el.attrs {
        a.push_str(&format!(" {}=\"{}\"", at.name, esc_attr(&at.value)));
    }
    if el.children.is_empty() {
        return if el.text.is_empty() { format!("{pad}<{name}{a}/>") } else { format!("{pad}<{name}{a}>{}</{name}>", esc_text(&el.text)) };
    }
    let inner: Vec<String> = el.children.iter().map(|k| xml_of(k, depth + 1, None, "")).collect();
    format!("{pad}<{name}{a}>\r\n{}\r\n{pad}</{name}>", inner.join("\r\n"))
}

/// ibcmd reverses the pairs of a stored Map both ways.
fn reverse_maps(el: &mut Element) {
    if el.local == "Value" && get(el, "xsi:type") == Some("v8:Map") {
        el.children.reverse();
    }
    el.children.iter_mut().for_each(reverse_maps);
}

fn names_picture(el: &Element) -> bool {
    (get(el, "xsi:type") == Some("v8ui:Picture") && get(el, "ref").is_some_and(|r| r.starts_with("v8ui:"))) || el.children.iter().any(names_picture)
}

fn is_uuid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36 && b.iter().enumerate().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { *c == b'-' } else { c.is_ascii_hexdigit() })
}

fn wrap64(s: &str, sep: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 64 * sep.len());
    for (i, ch) in s.as_bytes().chunks(64).enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(std::str::from_utf8(ch).unwrap_or(""));
    }
    out
}

fn encode_refs(el: &mut Element, refs: &DcsRefs, namespaces: &HashMap<String, String>) {
    let mut own_ns;
    let mut ns = namespaces;
    if refs.types.is_some() {
        if el.attrs.iter().any(|a| a.name.starts_with("xmlns:")) {
            own_ns = namespaces.clone();
            for a in &el.attrs {
                if let Some(p) = a.name.strip_prefix("xmlns:") {
                    own_ns.insert(p.to_string(), a.value.clone());
                }
            }
            ns = &own_ns;
        }
        // The readable schema names configuration types; the stored TypeDescription refers to them by id.
        if let Some((prefix, local)) = el.name.split_once(':') {
            if !local.contains(':') && (local == "Type" || local == "TypeSet") && ns.get(prefix).map(String::as_str) == Some("http://v8.1c.ru/8.1/data/core") {
                let value = el.text.trim().to_string();
                if let Some((qp, qn)) = value.split_once(':') {
                    let any_ref = qn == "AnyRef" || qn == "AnyIBRef";
                    if !qp.is_empty() && !qn.is_empty() && !qn.contains(':')
                        && ns.get(qp).map(String::as_str) == Some("http://v8.1c.ru/8.1/data/enterprise/current-config")
                        && (local == "Type" || any_ref)
                    {
                        if let Some(id) = refs.types.and_then(|t| t.get(qn)).filter(|id| is_uuid(id)).cloned() {
                            el.name = "v8:TypeId".into();
                            el.local = "TypeId".into();
                            el.text = id;
                            if el.attrs.len() == 1 {
                                remove(el, &format!("xmlns:{qp}"));
                            }
                        }
                    }
                }
            }
        }
    }
    let ty = get(el, "xsi:type").map(str::to_string);
    let is_color = ty.as_deref() == Some("v8ui:Color");
    let is_style_font = ty.as_deref() == Some("v8ui:Font") && get(el, "kind") == Some("StyleItem");
    if let Some(style_id) = refs.style_id.filter(|_| is_color || is_style_font) {
        let reference = if is_color { el.text.trim().to_string() } else { get(el, "ref").unwrap_or("").to_string() };
        if let Some(id) = reference.strip_prefix("style:").filter(|n| !n.is_empty()).and_then(style_id) {
            if is_color {
                el.text = format!("0:{id}");
            } else {
                set(el, "ref", &format!("0:{id}"));
            }
        }
    }
    // A common picture the export names in the ui namespace is stored by its id.
    if ty.as_deref() == Some("v8ui:Picture") {
        let named = get(el, "ref").and_then(|r| r.strip_prefix("v8ui:")).filter(|n| !n.is_empty()).map(str::to_string);
        if let Some(id) = named.and_then(|n| refs.common_picture_id.and_then(|f| f(&n))) {
            set(el, "ref", &format!("0:{id}"));
        }
    }
    let picture = ty.as_deref().and_then(|t| t.strip_suffix(":Picture")).filter(|p| !p.is_empty() && !p.contains(':')).map(str::to_string);
    if let Some(p) = &picture {
        let xmlns = format!("xmlns:{p}");
        let readable = || get(el, &xmlns) == Some(READABLE);
        if readable() && el.children.is_empty() && el.text.trim().is_empty() && el.attrs.len() == 2 {
            remove(el, &xmlns);
            set(el, "xsi:type", "v8ui:Picture");
        }
        let transparent = text_of(el, "LoadTransparent");
        if get(el, &xmlns) == Some(READABLE) && el.children.len() == 2 && (transparent == "true" || transparent == "false") {
            let r = text_of(el, "Ref");
            let compact = if let Some(n) = r.strip_prefix("StdPicture.").filter(|n| !n.is_empty()) {
                Some(format!("v8ui:{n}"))
            } else if let Some(n) = r.strip_prefix("CommonPicture.").filter(|n| !n.is_empty()) {
                refs.common_picture_id.and_then(|f| f(n)).map(|id| format!("0:{id}"))
            } else {
                None
            };
            if let Some(c) = compact {
                remove(el, &xmlns);
                set(el, "xsi:type", "v8ui:Picture");
                if transparent == "false" {
                    set(el, "t", "false");
                }
                set(el, "ref", &c);
                el.children.clear();
                el.text.clear();
            }
        }
        // A picture of its own is stored inline: its base64 in lines of 64.
        if get(el, &xmlns) == Some(READABLE) && el.children.len() == 2 && text_of(el, "LoadTransparent") == "true" {
            let abs = text_of(el, "Abs");
            if let Some(data) = (!abs.is_empty()).then(|| refs.picture_file.and_then(|f| f(&abs))).flatten() {
                remove(el, &xmlns);
                set(el, "xsi:type", "v8ui:Picture");
                el.children.clear();
                el.text = wrap64(&base64::engine::general_purpose::STANDARD.encode(data), "\r\n");
            }
        }
    }
    for child in el.children.iter_mut() {
        encode_refs(child, refs, ns);
    }
    if el.local == "conditionalAppearance" && names_picture(el) {
        for item in el.children.iter_mut() {
            item.children.retain(|k| !((k.local == "selection" || k.local == "filter") && k.children.is_empty() && k.text.trim().is_empty() && k.attrs.is_empty()));
        }
    }
}

/// The stored stream of a schema; `Err` with a note when Template.xml is not a schema.
pub fn dcs_stream(xml: &str, refs: Option<&DcsRefs>) -> Result<Vec<u8>, String> {
    let mut schema = parse::parse_with_xmlns(xml).map_err(|e| e.to_string())?;
    if schema.local != "DataCompositionSchema" {
        return Err("не схема компоновки".into());
    }
    if let Some(r) = refs {
        encode_refs(&mut schema, r, &HashMap::new());
    }
    reverse_maps(&mut schema);
    let (mut variants, mut templates, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for mut k in std::mem::take(&mut schema.children) {
        if is_template(&k.local) {
            templates.push(k);
            continue;
        }
        if k.local == "calculatedField" {
            if let Some(ap) = k.children.iter_mut().find(|x| x.local == "appearance") {
                if ap.children.is_empty() && ap.text.trim().is_empty() && ap.attrs.is_empty() {
                    // The platform projects this stored default format as an explicit empty appearance.
                    let mut item = parse::parse_with_xmlns(
                        "<dcscor:item xmlns:dcscor=\"http://v8.1c.ru/8.1/data-composition-system/core\" xmlns:dcsset=\"http://v8.1c.ru/8.1/data-composition-system/settings\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"dcsset:SettingsParameterValue\"><dcscor:use>false</dcscor:use><dcscor:parameter>Формат</dcscor:parameter><dcscor:value xsi:type=\"xs:string\"/></dcscor:item>",
                    )
                    .map_err(|e| e.to_string())?;
                    // the declarations resolve the names; the item is written without them
                    item.attrs.retain(|a| !a.name.starts_with("xmlns"));
                    ap.children.push(item);
                }
            }
        }
        if k.local == "settingsVariant" {
            if let Some(i) = k.children.iter().position(|x| x.local == "settings") {
                variants.push(k.children.remove(i));
            }
        }
        rest.push(k);
    }
    // A table cell of an area template keeps its appearance by index into a list after the schema.
    let mut looks: Vec<String> = Vec::new();
    fn cells(el: &mut Element, looks: &mut Vec<String>) {
        for k in el.children.iter_mut() {
            if k.local == "tableCell" {
                let look = k.children.iter().position(|x| x.local == "appearance");
                let key = look.map(|i| k.children[i].children.iter().map(|x| xml_of(x, 2, None, "")).collect::<Vec<_>>().join("\r\n")).unwrap_or_default();
                let index = looks.iter().position(|l| *l == key).unwrap_or_else(|| {
                    looks.push(key.clone());
                    looks.len() - 1
                });
                let r = Element { name: "dcsat:appIndex".into(), local: "appIndex".into(), prefix: "dcsat".into(), text: index.to_string(), ..Default::default() };
                match look {
                    Some(i) => k.children[i] = r,
                    None => k.children.push(r),
                }
            }
            cells(k, looks);
        }
    }
    for t in templates.iter_mut() {
        // the walk starts from a list holding the templates: a template itself is never a cell
        cells(t, &mut looks);
    }
    let look_list: Vec<String> = looks
        .iter()
        .map(|key| {
            let open = format!("\t<appearance xmlns=\"http://v8.1c.ru/8.1/data-composition-system/area-template\"{DCS_NS} xsi:type=\"TableCellAppearance\"");
            if key.is_empty() { format!("{open}/>") } else { format!("{open}>\r\n{key}\r\n\t</appearance>") }
        })
        .collect();
    let head = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n";
    let schema_file = |list: &[Element], after: &[String]| {
        let open = format!("<SchemaFile xmlns=\"\"{XS_NS}>\r\n");
        let area = if after.is_empty() { "" } else { " xmlns:dcsat=\"http://v8.1c.ru/8.1/data-composition-system/area-template\"" };
        let body = if list.is_empty() {
            "\t<dataCompositionSchema xmlns=\"http://v8.1c.ru/8.1/data-composition-system/schema\"/>".to_string()
        } else {
            format!(
                "\t<dataCompositionSchema xmlns=\"http://v8.1c.ru/8.1/data-composition-system/schema\"{DCS_NS}{area}>\r\n{}\r\n\t</dataCompositionSchema>",
                list.iter().map(|k| xml_of(k, 2, None, "")).collect::<Vec<_>>().join("\r\n")
            )
        };
        let tail = if after.is_empty() { String::new() } else { format!("\r\n{}", after.join("\r\n")) };
        format!("{head}{open}{body}{tail}\r\n</SchemaFile>")
    };
    let xdto = refs.is_some_and(|r| r.xdto);
    let mut docs = vec![if xdto { xdto_schema_file(head, &rest, &[]) } else { schema_file(&rest, &[]) }];
    for s in &variants {
        if xdto {
            docs.push(xdto_settings(head, s));
            continue;
        }
        let mut own: Vec<Attr> = s.attrs.iter().filter(|a| a.name.starts_with("xmlns")).cloned().collect();
        // 8.5 reads a standard picture of the settings only under the palette namespace.
        if refs.is_some_and(|r| r.v85) && !own.iter().any(|a| a.name == "xmlns:pal") {
            let pal = Attr { name: "xmlns:pal".into(), local: "pal".into(), ns: String::new(), value: "http://v8.1c.ru/8.1/data/ui/colors/palette".into() };
            let at = own.iter().position(|a| a.name.starts_with("xmlns:") && a.name.as_str() > "xmlns:pal").unwrap_or(own.len());
            own.insert(at, pal);
        }
        let el = Element { name: "Settings".into(), local: "Settings".into(), attrs: own, children: s.children.clone(), text: s.text.clone(), ..Default::default() };
        let x = xml_of(&el, 0, Some("Settings"), &format!(" xmlns=\"http://v8.1c.ru/8.1/data-composition-system/settings\"{XS_NS}{DCS_NS}"));
        docs.push(format!("{head}{}", x.replace("<dcsset:", "<").replace("</dcsset:", "</")));
    }
    docs.push(if xdto { xdto_schema_file(head, &templates, &look_list) } else { schema_file(&templates, &look_list) });
    let head_len = 8 + 8 * (1 + variants.len());
    let mut out = Vec::with_capacity(head_len + docs.iter().map(String::len).sum::<usize>());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(variants.len() as u32).to_le_bytes());
    for d in docs.iter().take(variants.len() + 1) {
        out.extend_from_slice(&(d.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    for d in &docs {
        out.extend_from_slice(d.as_bytes());
    }
    Ok(out)
}

// ---------------------------------------------------------------- the platform's serializer

const NS_SETTINGS: &str = "http://v8.1c.ru/8.1/data-composition-system/settings";
const NS_XS: &str = "http://www.w3.org/2001/XMLSchema";
const NS_XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The prefixes the settings serializer gives the namespaces it declares itself.
fn settings_prefix(ns: &str) -> Option<&'static str> {
    Some(match ns {
        NS_SETTINGS => "dcsset",
        "http://v8.1c.ru/8.1/data-composition-system/core" => "dcscor",
        "http://v8.1c.ru/8.1/data-composition-system/common" => "dcscom",
        "http://v8.1c.ru/8.1/data/core" => "v8",
        "http://v8.1c.ru/8.1/data/ui" => "v8ui",
        "http://v8.1c.ru/8.1/data/ui/style" => "style",
        "http://v8.1c.ru/8.1/data/ui/fonts/system" => "sys",
        "http://v8.1c.ru/8.1/data/ui/colors/web" => "web",
        "http://v8.1c.ru/8.1/data/ui/colors/windows" => "win",
        "http://v8.1c.ru/8.1/data/enterprise/current-config" => "cfg",
        NS_XS => "xs",
        _ => return None,
    })
}

/// The root declarations of a variant's settings document.
const SETTINGS_ROOT: [(&str, &str); 9] = [
    ("dcscor", "http://v8.1c.ru/8.1/data-composition-system/core"),
    ("style", "http://v8.1c.ru/8.1/data/ui/style"),
    ("sys", "http://v8.1c.ru/8.1/data/ui/fonts/system"),
    ("v8", "http://v8.1c.ru/8.1/data/core"),
    ("v8ui", "http://v8.1c.ru/8.1/data/ui"),
    ("web", "http://v8.1c.ru/8.1/data/ui/colors/web"),
    ("win", "http://v8.1c.ru/8.1/data/ui/colors/windows"),
    ("xs", NS_XS),
    ("xsi", NS_XSI),
];

#[derive(Clone)]
struct Scope {
    default: String,
    prefixes: Vec<(String, String)>,
    settings: bool,
}

impl Scope {
    fn prefix_of(&self, ns: &str) -> Option<&str> {
        self.prefixes.iter().rev().find(|(_, n)| n == ns).map(|(p, _)| p.as_str())
    }
}

/// A QName of the source resolved by the element's own declarations.
fn resolve_qname<'a>(el: &Element, q: &'a str) -> (String, &'a str) {
    match q.split_once(':') {
        Some((p, l)) => (el.nsmap.get(p).cloned().unwrap_or_else(|| format!("?{p}")), l),
        None => (el.nsmap.get("").cloned().unwrap_or_default(), q),
    }
}

fn esc_value(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// The name of a QName in scope, declaring a prefix on the element when none is.
fn qname_in(scope: &mut Scope, decls: &mut Vec<(String, String)>, depth: usize, ns: &str, local: &str) -> String {
    if ns == scope.default {
        return local.to_string();
    }
    if let Some(p) = scope.prefix_of(ns) {
        return format!("{p}:{local}");
    }
    let p = match settings_prefix(ns).filter(|_| scope.settings) {
        Some(p) => p.to_string(),
        None => format!("d{depth}p{}", decls.iter().filter(|(k, _)| k.starts_with('d') && k.contains('p')).count() + 1),
    };
    decls.push((p.clone(), ns.to_string()));
    scope.prefixes.push((p.clone(), ns.to_string()));
    format!("{p}:{local}")
}

fn xdto_of(el: &Element, depth: usize, parent: &Scope, out: &mut String) {
    let mut scope = parent.clone();
    let mut default_decl: Option<String> = None;
    let name = if el.ns == scope.default {
        el.local.clone()
    } else if let Some(p) = scope.prefix_of(&el.ns) {
        format!("{p}:{}", el.local)
    } else {
        scope.default = el.ns.clone();
        default_decl = Some(el.ns.clone());
        el.local.clone()
    };
    let mut decls: Vec<(String, String)> = Vec::new();
    let mut attrs: Vec<(String, String)> = Vec::new();
    for a in &el.attrs {
        if a.name == "xmlns" || a.name.starts_with("xmlns:") {
            continue;
        }
        if a.ns == NS_XSI && a.local == "type" {
            let (ns, local) = resolve_qname(el, &a.value);
            let v = qname_in(&mut scope, &mut decls, depth, &ns, local);
            attrs.push(("xsi:type".into(), v));
        } else {
            attrs.push((a.name.clone(), a.value.clone()));
        }
    }
    let is_type = el.children.is_empty() && (el.local == "Type" || el.local == "TypeSet") && el.ns == "http://v8.1c.ru/8.1/data/core";
    let text = if is_type && !el.text.trim().is_empty() {
        let v = el.text.trim().to_string();
        let (ns, local) = resolve_qname(el, &v);
        if ns.starts_with('?') { v.clone() } else { qname_in(&mut scope, &mut decls, depth, &ns, local) }
    } else {
        el.text.clone()
    };
    let pad = "\t".repeat(depth - 1);
    out.push_str(&pad);
    out.push('<');
    out.push_str(&name);
    if let Some(d) = &default_decl {
        out.push_str(&format!(" xmlns=\"{}\"", esc_value(d)));
    }
    for (p, ns) in &decls {
        out.push_str(&format!(" xmlns:{p}=\"{}\"", esc_value(ns)));
    }
    for (n, v) in &attrs {
        out.push_str(&format!(" {n}=\"{}\"", esc_value(v)));
    }
    if el.children.is_empty() {
        if text.is_empty() {
            out.push_str("/>");
        } else {
            out.push('>');
            out.push_str(&esc_text(&text));
            out.push_str(&format!("</{name}>"));
        }
        return;
    }
    out.push_str(">\r\n");
    if el.local == "appearance" {
        scope.settings = true;
    }
    for (i, k) in el.children.iter().enumerate() {
        if i > 0 {
            out.push_str("\r\n");
        }
        xdto_of(k, depth + 1, &scope, out);
    }
    out.push_str(&format!("\r\n{pad}</{name}>"));
}

fn xdto_schema_file(head: &str, list: &[Element], after: &[String]) -> String {
    let scope = Scope { default: "http://v8.1c.ru/8.1/data-composition-system/schema".into(), prefixes: vec![("xs".into(), NS_XS.into()), ("xsi".into(), NS_XSI.into())], settings: false };
    let open = format!("<SchemaFile xmlns=\"\"{XS_NS}>\r\n");
    let body = if list.is_empty() {
        "\t<dataCompositionSchema xmlns=\"http://v8.1c.ru/8.1/data-composition-system/schema\"/>".to_string()
    } else {
        let mut b = String::from("\t<dataCompositionSchema xmlns=\"http://v8.1c.ru/8.1/data-composition-system/schema\">\r\n");
        for (i, k) in list.iter().enumerate() {
            if i > 0 {
                b.push_str("\r\n");
            }
            xdto_of(k, 3, &scope, &mut b);
        }
        b.push_str("\r\n\t</dataCompositionSchema>");
        b
    };
    let tail = if after.is_empty() { String::new() } else { format!("\r\n{}", after.join("\r\n")) };
    format!("{head}{open}{body}{tail}\r\n</SchemaFile>")
}

fn xdto_settings(head: &str, s: &Element) -> String {
    let mut scope = Scope { default: NS_SETTINGS.into(), prefixes: SETTINGS_ROOT.iter().map(|(p, n)| (p.to_string(), n.to_string())).collect(), settings: true };
    let mut out = format!("{head}<Settings xmlns=\"{NS_SETTINGS}\"");
    for (p, n) in SETTINGS_ROOT {
        out.push_str(&format!(" xmlns:{p}=\"{n}\""));
    }
    if s.children.is_empty() {
        out.push_str("/>");
        return out;
    }
    out.push_str(">\r\n");
    scope.settings = true;
    for (i, k) in s.children.iter().enumerate() {
        if i > 0 {
            out.push_str("\r\n");
        }
        xdto_of(k, 2, &scope, &mut out);
    }
    out.push_str("\r\n</Settings>");
    out
}
