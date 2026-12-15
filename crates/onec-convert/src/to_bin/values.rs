//! Types and values of an object's properties as the platform stores them
//! (port of the value part of v8conv web/v8-build.js).
use super::brace::{br, s, B};
use super::tables::{canonical_prefix, table, PLATFORM};
use crate::tree::parse::Element;
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const NIL: &str = "00000000-0000-0000-0000-000000000000";
const TYPE_DESIGN_REF: &str = "5c14e26f-099b-4d37-84a6-b433d87400da";
const TYPE_FIXED_ARRAY: &str = "4500381b-db30-4a10-9db4-990038032acf";

static TYPE_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap()
});

/// XML name of the object's own generated types -> TypeId.
pub type OwnTypes = HashMap<String, String>;

// ---------------------------------------------------------------- element helpers

/// The trimmed text of a child (or of the element itself when `tag` is empty).
pub fn t(el: Option<&Element>, tag: &str) -> String {
    let k = if tag.is_empty() {
        el
    } else {
        el.and_then(|e| e.kid(tag))
    };
    k.map(|k| k.text.trim().to_string()).unwrap_or_default()
}
pub fn kid<'a>(el: Option<&'a Element>, tag: &str) -> Option<&'a Element> {
    el.and_then(|e| e.kid(tag))
}
pub fn kids<'a>(el: Option<&'a Element>, tag: &'a str) -> Vec<&'a Element> {
    el.map(|e| e.kids_named(tag).collect()).unwrap_or_default()
}
/// An attribute by its name as written (`xsi:type`).
pub fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.value.as_str())
}
/// Attributes that are not namespace declarations.
fn plain_attrs(el: &Element) -> usize {
    el.attrs
        .iter()
        .filter(|a| !a.name.starts_with("xmlns"))
        .count()
}
fn no_attrs(el: &Element) -> bool {
    el.attrs.is_empty()
}

/// `<Prop>true</Prop>` -> "1"/"0".
pub fn bool_of(el: Option<&Element>, tag: &str) -> B {
    let v = t(el, tag);
    B::from(if v == "true" || v == "1" { "1" } else { "0" })
}

/// `<Synonym>` -> `{n,"lang","text",...}`.
pub fn local_string(el: Option<&Element>) -> B {
    let items = kids(el, "item");
    if items.is_empty() {
        return br!["0"];
    }
    let mut out = vec![B::from(items.len())];
    for i in items {
        out.push(s(t(Some(i), "lang")));
        out.push(s(i
            .kid("content")
            .map(|c| c.text.clone())
            .unwrap_or_default()));
    }
    B::L(out)
}

/// `{3,{1,0,id},"Name",{synonym},"comment",0,0,NIL,0}`
pub fn name_block(id: &str, props: Option<&Element>) -> B {
    br![
        "3",
        br!["1", "0", id],
        s(t(props, "Name")),
        local_string(kid(props, "Synonym")),
        s(kid(props, "Comment")
            .map(|c| c.text.clone())
            .unwrap_or_default()),
        "0",
        "0",
        NIL,
        "0"
    ]
}

/// Pick a token from a declarative map, noting an unknown value.
pub fn pick(map: &[(&str, &str)], v: &str, what: &str, note: &mut dyn FnMut(String)) -> B {
    if let Some((_, code)) = map.iter().find(|(k, _)| *k == v) {
        return B::from(*code);
    }
    note(format!("{what} {v}"));
    B::from(map[0].1)
}

// ---------------------------------------------------------------- types

/// The value of a `<Type>` with its prefix brought to the canonical one, and the namespace
/// when it differs from what the prefix says (TYPE_NAMESPACE_INFO of the JS).
struct TypeInfo {
    value: String,
    namespace: Option<String>,
    prefix: String,
}
fn type_info(el: &Element) -> TypeInfo {
    let mut value = el.text.trim().to_string();
    let mut namespace = None;
    let mut prefix = String::new();
    if el.children.is_empty() && (el.local == "Type" || el.local == "TypeSet") {
        let colon = value.find(':');
        if colon.is_some_and(|c| c > 0) || (colon.is_none() && !value.is_empty()) {
            prefix = colon.map(|c| value[..c].to_string()).unwrap_or_default();
            let ns = el.nsmap.get(&prefix).cloned();
            if let Some(ns) = &ns {
                if let Some(canon) = canonical_prefix(ns) {
                    if canon != prefix {
                        value = format!("{canon}:{}", &value[colon.map(|c| c + 1).unwrap_or(0)..]);
                    }
                }
            }
            if ns.as_deref().and_then(canonical_prefix) != Some(prefix.as_str()) {
                namespace = ns;
            }
        }
    }
    TypeInfo {
        value,
        namespace,
        prefix,
    }
}

fn canonical_int(v: &str) -> String {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^([+-]?)(?:(\d+)(?:\.0*)?|\.0+)$").unwrap());
    let Some(c) = RE.captures(v) else {
        return v.into();
    };
    let digits = c
        .get(2)
        .map(|d| {
            let t = d.as_str().trim_start_matches('0');
            if t.is_empty() {
                "0".to_string()
            } else {
                t.to_string()
            }
        })
        .unwrap_or_else(|| "0".into());
    if &c[1] == "-" && digits != "0" {
        format!("-{digits}")
    } else {
        digits
    }
}

fn qualifier(
    q: Option<&Element>,
    prop: &str,
    allowed: &[&str],
    note: &mut dyn FnMut(String),
) -> String {
    let Some(v) = kid(q, prop) else {
        return String::new();
    };
    let r = v.text.trim().to_string();
    if !allowed.contains(&r.as_str()) {
        note(format!(
            "{}.{prop}: значение {r} не переводится",
            q.map(|q| q.local.as_str()).unwrap_or("")
        ));
    }
    r
}

/// `<Type>` -> `{"Pattern", ...}`.
pub fn pattern(el: Option<&Element>, own: &OwnTypes, note: &mut dyn FnMut(String)) -> B {
    let mut out = vec![s("Pattern")];
    let Some(el) = el else { return B::L(out) };
    let sq = el.kid("StringQualifiers");
    let nq = el.kid("NumberQualifiers");
    let dq = el.kid("DateQualifiers");
    let bq = el.kid("BinaryDataQualifiers");
    let p = &*PLATFORM;
    for c in &el.children {
        let info = type_info(c);
        let v = info.value.clone();
        if c.local == "TypeId" {
            if TYPE_ID.is_match(&v) {
                out.push(br![s("#"), v.to_lowercase()]);
            } else {
                note(format!("TypeId: идентификатор {v} не переводится"));
            }
            continue;
        }
        if c.local != "Type" && c.local != "TypeSet" {
            continue;
        }
        let local = &v[v.find(':').map(|i| i + 1).unwrap_or(0)..];
        if let Some(ns) = &info.namespace {
            if canonical_prefix(ns).is_none() && matches!(info.prefix.as_str(), "xs" | "v8" | "cfg")
            {
                match p.by_name.get(&format!("{ns} {local}")) {
                    Some(id) => out.push(br![s("#"), id]),
                    None => note(format!("тип {v} не переводится")),
                }
                continue;
            }
        }
        match v.as_str() {
            "xs:string" => {
                let len = if sq.is_some() {
                    canonical_int(&t(sq, "Length"))
                } else {
                    "0".into()
                };
                let fixed = qualifier(sq, "AllowedLength", &["Fixed", "Variable"], note) == "Fixed";
                out.push(if len == "0" && !fixed {
                    br![s("S")]
                } else {
                    br![s("S"), len, if fixed { "0" } else { "1" }]
                });
            }
            "xs:decimal" => {
                let nd = if nq.is_some() {
                    canonical_int(&t(nq, "Digits"))
                } else {
                    "0".into()
                };
                let nf = if nq.is_some() {
                    canonical_int(&t(nq, "FractionDigits"))
                } else {
                    "0".into()
                };
                let sign =
                    qualifier(nq, "AllowedSign", &["Any", "Nonnegative"], note) == "Nonnegative";
                let ns = if sign { "1" } else { "0" };
                out.push(if nd == "0" && nf == "0" && ns == "0" {
                    br![s("N")]
                } else {
                    br![s("N"), nd, nf, ns]
                });
            }
            "xs:boolean" => out.push(br![s("B")]),
            "xs:base64Binary" => {
                let mut len = canonical_int(&t(bq, "Length"));
                if len.is_empty() {
                    len = "0".into();
                }
                let fixed = qualifier(bq, "AllowedLength", &["Fixed", "Variable"], note) == "Fixed";
                out.push(if len == "0" && !fixed {
                    br![s("R")]
                } else {
                    br![s("R"), len, if fixed { "0" } else { "1" }]
                });
            }
            "v8:Null" => out.push(br![s("L")]),
            "xs:dateTime" => {
                let f = qualifier(dq, "DateFractions", &["Date", "Time", "DateTime"], note);
                out.push(match f.as_str() {
                    "Date" => br![s("D"), s("D")],
                    "Time" => br![s("D"), s("T")],
                    _ => br![s("D")],
                });
            }
            _ if own.contains_key(&v) => out.push(br![s("#"), &own[&v]]),
            _ => {
                let mut id = if info.namespace.is_none() || !p.scoped.contains(&v) {
                    p.by_name.get(&v).cloned()
                } else {
                    None
                };
                if let Some(ns) = info.namespace.as_ref().filter(|n| !n.is_empty()) {
                    if let Some(q) = p.by_name.get(&format!("{ns} {local}")) {
                        id = Some(q.clone());
                    }
                }
                match id {
                    Some(id) => out.push(br![s("#"), id]),
                    None => note(format!("тип {v} не переводится")),
                }
            }
        }
    }
    B::L(out)
}

// ---------------------------------------------------------------- values

fn tabular_value(k: &str) -> String {
    table("TABULAR_VALUE")
        .get(k)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// A typed value element (MinValue, FillValue...) -> `{"U"}`, `{"N",5}`, `{"S","x"}`...
pub fn typed_value(el: Option<&Element>, own: &OwnTypes, note: &mut dyn FnMut(String)) -> B {
    let Some(el) = el else { return br![s("U")] };
    if let Some(v) = external_value(el, own) {
        return v;
    }
    note(format!(
        "значение {}",
        attr(el, "xsi:type").unwrap_or("undefined")
    ));
    br![s("U")]
}

static LINE_DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)$").unwrap());
static DATE_TIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d$").unwrap());

pub fn external_value(el: &Element, own: &OwnTypes) -> Option<B> {
    if plain_attrs(el) != 1 {
        return None;
    }
    let ty = attr(el, "xsi:type");
    let value = el.text.trim();
    match ty {
        Some("v8:TypeDescription") => {
            if !value.is_empty() || !valid_line_type_description(el) {
                return None;
            }
            let mut unknown = false;
            let d = pattern(Some(el), own, &mut |_| unknown = true);
            return (!unknown).then(|| br![s("#"), tabular_value("description"), d]);
        }
        Some("v8:Map") => {
            if !value.is_empty() {
                return None;
            }
            let mut pairs = vec![B::from(el.children.len())];
            for pair in &el.children {
                if pair.local != "pair"
                    || !pair.text.trim().is_empty()
                    || !no_attrs(pair)
                    || pair.children.len() != 2
                {
                    return None;
                }
                let k = external_value(pair.kid("Key")?, own)?;
                let v = external_value(pair.kid("Value")?, own)?;
                pairs.push(br![k, v]);
            }
            return Some(br![s("#"), tabular_value("map"), B::L(pairs)]);
        }
        Some("v8:FixedArray") => {
            if !value.is_empty() {
                return None;
            }
            let mut entries = vec![B::from(el.children.len())];
            for c in &el.children {
                if c.local != "Value" {
                    return None;
                }
                entries.push(external_value(c, own)?);
            }
            return Some(br![s("#"), TYPE_FIXED_ARRAY, B::L(entries)]);
        }
        _ => {}
    }
    if !el.children.is_empty() {
        return None;
    }
    if ty == Some("xr:DesignTimeRef") {
        let ids: Vec<&str> = value.split('.').collect();
        if ids.len() == 2 && ids.iter().all(|i| TYPE_ID.is_match(i)) {
            return Some(br![s("#"), TYPE_DESIGN_REF, br!["0", ids[0], ids[1]]]);
        }
        return None;
    }
    if attr(el, "xsi:nil") == Some("true") && value.is_empty() {
        return Some(br![s("U")]);
    }
    match ty {
        Some("ent:AccountType") => {
            let code = table("ACCOUNT_TYPES")
                .as_object()?
                .iter()
                .find(|(_, v)| v.as_str() == Some(value))
                .map(|(k, _)| k.clone())?;
            Some(br![s("#"), tabular_value("account"), code])
        }
        Some("xs:string") => Some(br![s("S"), s(el.text.clone())]),
        Some("xs:decimal") if LINE_DECIMAL.is_match(value) => Some(br![s("N"), value]),
        Some("xs:boolean") if value == "true" || value == "false" => {
            Some(br![s("B"), if value == "true" { "1" } else { "0" }])
        }
        Some("xs:dateTime") if DATE_TIME.is_match(value) => {
            Some(br![s("D"), value.replace(['-', 'T', ':'], "")])
        }
        _ => None,
    }
}

fn valid_line_type_description(el: &Element) -> bool {
    let quals: [(&str, &[(&str, &str)]); 3] = [
        (
            "StringQualifiers",
            &[
                ("Length", r"^\d+$"),
                ("AllowedLength", "^(Fixed|Variable)$"),
            ],
        ),
        (
            "NumberQualifiers",
            &[
                ("Digits", r"^\d+$"),
                ("FractionDigits", r"^\d+$"),
                ("AllowedSign", "^(Any|Nonnegative)$"),
            ],
        ),
        (
            "DateQualifiers",
            &[("DateFractions", "^(Date|Time|DateTime)$")],
        ),
    ];
    let mut seen = Vec::new();
    for part in &el.children {
        if ["Type", "TypeSet", "TypeId"].contains(&part.local.as_str()) {
            if !part.children.is_empty()
                || part.text.trim().is_empty()
                || !part.attrs.iter().all(|a| a.name.starts_with("xmlns:"))
            {
                return false;
            }
            continue;
        }
        let Some((_, accepted)) = quals.iter().find(|(n, _)| *n == part.local) else {
            return false;
        };
        if seen.contains(&part.local) || !part.text.trim().is_empty() || !no_attrs(part) {
            return false;
        }
        seen.push(part.local.clone());
        let mut fields = Vec::new();
        for f in &part.children {
            let Some((_, re)) = accepted.iter().find(|(n, _)| *n == f.local) else {
                return false;
            };
            if fields.contains(&f.local)
                || !f.children.is_empty()
                || !no_attrs(f)
                || !Regex::new(re).unwrap().is_match(f.text.trim())
            {
                return false;
            }
            fields.push(f.local.clone());
        }
        if fields.len() != accepted.len() {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------- links

/// Resolves a data path (Kind.Name.Attribute.X...) to member references.
pub type Members<'a> = dyn Fn(&str) -> Option<Vec<B>> + 'a;

pub fn link_by_type(el: Option<&Element>, members: &Members) -> Option<B> {
    let Some(el) = el else {
        return Some(br!["3", "0", "0"]);
    };
    if !el.text.trim().is_empty() || !no_attrs(el) {
        return None;
    }
    if el.children.is_empty() {
        return Some(br!["3", "0", "0"]);
    }
    if el.children.len() != 2 {
        return None;
    }
    let path = el.kid("DataPath")?;
    let item = el.kid("LinkItem")?;
    let item_v = item.text.trim();
    if !path.children.is_empty()
        || !no_attrs(path)
        || !item.children.is_empty()
        || !no_attrs(item)
        || item_v.is_empty()
        || !item_v.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let value = path.text.trim();
    if value == "0" {
        return Some(br!["3", "1", br!["0"], item_v]);
    }
    let refs = members(value).filter(|r| !r.is_empty())?;
    let mut out = vec![B::from("3"), B::from(refs.len())];
    out.extend(refs);
    out.push(B::from(item_v));
    Some(B::L(out))
}

pub fn choice_member_refs(value: &str, members: &Members) -> Option<Vec<B>> {
    if let Some(r) = members(value) {
        return Some(r);
    }
    let steps: Vec<&str> = value.split('/').collect();
    if steps.len() > 1
        && steps
            .iter()
            .all(|st| st.starts_with("0:") && TYPE_ID.is_match(&st[2..]))
    {
        return Some(
            steps
                .iter()
                .map(|st| br!["0", st[2..].to_lowercase()])
                .collect(),
        );
    }
    None
}

pub fn choice_links(prop: &Element, version: &str, members: &Members) -> Option<B> {
    if !prop.text.trim().is_empty() || !no_attrs(prop) {
        return None;
    }
    let mut out = vec![B::from(version), B::from(prop.children.len())];
    for link in &prop.children {
        if link.local != "Link"
            || !link.text.trim().is_empty()
            || !no_attrs(link)
            || link.children.len() != 3
        {
            return None;
        }
        let name = link.kid("Name")?;
        let path = link.kid("DataPath")?;
        let flag = link.kid("ValueChange")?;
        let fv = flag.text.trim();
        if !name.children.is_empty()
            || !no_attrs(name)
            || !path.children.is_empty()
            || path.attrs.len() != 1
            || attr(path, "xsi:type") != Some("xs:string")
            || !flag.children.is_empty()
            || !no_attrs(flag)
            || !(fv == "Clear" || fv == "DontChange")
        {
            return None;
        }
        let refs = choice_member_refs(path.text.trim(), members)?;
        out.push(s(name.text.clone()));
        out.push(B::from(refs.len()));
        out.extend(refs);
        out.push(B::from(if fv == "DontChange" { "1" } else { "0" }));
    }
    Some(B::L(out))
}

pub fn choice_parameters(prop: &Element, own: &OwnTypes) -> Option<B> {
    if !prop.text.trim().is_empty() || !no_attrs(prop) {
        return None;
    }
    let mut out = vec![B::from("0"), B::from(prop.children.len())];
    for item in &prop.children {
        let value = item.kid("value")?;
        let name = attr(item, "name")?;
        if item.local != "item"
            || !item.text.trim().is_empty()
            || item.attrs.len() != 1
            || item.children.len() != 1
        {
            return None;
        }
        out.push(s(name));
        out.push(external_value(value, own)?);
    }
    Some(B::L(out))
}

// ---------------------------------------------------------------- property reader

/// Reads one `<Properties>` element into brace values, collecting notes:
///
/// ```ignore
/// let x = Prop::new(p, own, &mut note);
/// brace! {x.bool("MultiLine"), x.local("ToolTip"), x.pick("QuickChoice", QUICK_CHOICE)}
/// ```
pub struct Prop<'a> {
    pub el: Option<&'a Element>,
    own: &'a OwnTypes,
    note: RefCell<&'a mut dyn FnMut(String)>,
}

impl<'a> Prop<'a> {
    pub fn new(
        el: Option<&'a Element>,
        own: &'a OwnTypes,
        note: &'a mut dyn FnMut(String),
    ) -> Self {
        Self {
            el,
            own,
            note: RefCell::new(note),
        }
    }
    /// Reports a problem with this property set.
    pub fn note(&self, m: impl Into<String>) {
        (self.note.borrow_mut())(m.into())
    }
    /// A child element.
    pub fn kid(&self, tag: &str) -> Option<&'a Element> {
        kid(self.el, tag)
    }
    /// The trimmed text of a child.
    pub fn text(&self, tag: &str) -> String {
        t(self.el, tag)
    }
    /// The text of a child as a quoted string.
    pub fn str(&self, tag: &str) -> B {
        s(self.text(tag))
    }
    /// `true`/`1` as `1`, anything else as `0`.
    pub fn bool(&self, tag: &str) -> B {
        bool_of(self.el, tag)
    }
    /// A multi-language string.
    pub fn local(&self, tag: &str) -> B {
        local_string(self.kid(tag))
    }
    /// A type description.
    pub fn pattern(&self, tag: &str) -> B {
        pattern(self.kid(tag), self.own, *self.note.borrow_mut())
    }
    /// A typed value (`{"S",""}`, `{"N",0}` ...).
    pub fn value(&self, tag: &str) -> B {
        self.value_of(self.kid(tag))
    }
    /// A typed value of any element, read with this reader's types and notes.
    pub fn value_of(&self, el: Option<&Element>) -> B {
        typed_value(el, self.own, *self.note.borrow_mut())
    }
    /// An enumeration value through its code table; the tag names it in notes.
    pub fn pick(&self, tag: &str, map: &[(&str, &str)]) -> B {
        pick(map, &self.text(tag), tag, *self.note.borrow_mut())
    }
}
