//! Port of tools/edt-xml/shape.mjs.
use crate::tree::parse::Element;

pub fn lc(s: &str) -> String {
    let b = s.as_bytes();
    let run = b.iter().take_while(|c| c.is_ascii_uppercase()).count();
    if run >= 2 {
        if run == b.len() {
            return s.to_ascii_lowercase();
        }
        if b[run].is_ascii_lowercase() {
            return s[..run - 1].to_ascii_lowercase() + &s[run - 1..];
        }
        return s.into();
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Nil,
    Empty,
    Text,
    Local,
    Type,
    List,
    Records,
    Record,
}

fn is_type_part(l: &str) -> bool {
    matches!(l, "Type" | "TypeSet" | "TypeId")
        || (l.ends_with("Qualifiers")
            && l.len() > 10
            && l[..l.len() - 10]
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_'))
}

pub fn shape_of(e: &Element) -> Shape {
    if e.attr("nil") == Some("true") {
        return Shape::Nil;
    }
    let ch = &e.children;
    if ch.is_empty() {
        return if e.text.is_empty() && e.attr("type").is_none() {
            Shape::Empty
        } else {
            Shape::Text
        };
    }
    if ch
        .iter()
        .all(|c| c.local == "item" && c.kid("lang").is_some() && c.kid("content").is_some())
    {
        return Shape::Local;
    }
    if ch
        .iter()
        .any(|c| matches!(c.local.as_str(), "Type" | "TypeSet" | "TypeId"))
        && ch.iter().all(|c| is_type_part(&c.local))
    {
        return Shape::Type;
    }
    let first = &ch[0].local;
    if ch.iter().all(|c| &c.local == first) {
        return if ch.iter().all(|c| c.children.is_empty()) {
            Shape::List
        } else {
            Shape::Records
        };
    }
    Shape::Record
}

pub fn rename(ctx: &str, local: &str) -> Option<&'static str> {
    match (ctx, local) {
        ("@ChoiceParameterLinks", "DataPath") => Some("field"),
        ("@ChoiceParameterLinks", "ValueChange") => Some("changeMode"),
        ("@LinkByType", "DataPath") => Some("field"),
        ("@Picture", "Ref") => Some("picture"),
        _ => None,
    }
}

pub fn value_map(prop: &str, v: &str) -> Option<&'static str> {
    match (prop, v) {
        ("UsePurposes", "PlatformApplication") => Some("PersonalComputer"),
        ("UsePurposes", "MobilePlatformApplication") => Some("MobileDevice"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct Prop<'a> {
    pub local: String,
    pub attr: bool,
    pub value: String,
    pub el: Option<&'a Element>,
}

pub fn record_props(e: &Element) -> Vec<Prop<'_>> {
    let mut out: Vec<Prop> = e
        .attrs
        .iter()
        .filter(|a| !a.name.starts_with("xmlns") && a.local != "type" && a.local != "nil")
        .map(|a| Prop {
            local: a.local.clone(),
            attr: true,
            value: a.value.clone(),
            el: None,
        })
        .collect();
    for c in &e.children {
        if c.local == "CharacteristicTypes" || c.local == "CharacteristicValues" {
            out.push(Prop {
                local: c.local.clone(),
                attr: true,
                value: c.attr("from").unwrap_or("").into(),
                el: None,
            });
            for g in &c.children {
                out.push(Prop {
                    local: g.local.clone(),
                    attr: false,
                    value: String::new(),
                    el: Some(g),
                });
            }
        } else {
            out.push(Prop {
                local: c.local.clone(),
                attr: false,
                value: String::new(),
                el: Some(c),
            });
        }
    }
    out
}

pub fn feature_of(ctx: &str, local: &str) -> String {
    rename(ctx, local)
        .map(String::from)
        .unwrap_or_else(|| lc(local))
}

pub fn value_key(e: &Element) -> String {
    if e.attr("nil") == Some("true") {
        return "@nil".into();
    }
    let head = e
        .attr("type")
        .map(|t| format!("{{{t}}}"))
        .unwrap_or_default();
    if e.children.is_empty() {
        return head + &e.text;
    }
    head + &e
        .children
        .iter()
        .map(|c| {
            let a: Vec<String> = c
                .attrs
                .iter()
                .map(|x| format!("{}={}", x.local, x.value))
                .collect();
            let a = if a.is_empty() {
                String::new()
            } else {
                format!("[{}]", a.join(","))
            };
            format!("{}{a}({})", c.local, value_key(c))
        })
        .collect::<String>()
}
