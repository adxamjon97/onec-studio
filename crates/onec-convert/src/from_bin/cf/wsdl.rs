//! The namespaces of a WS reference's WSDL as the export writes them (port of v8-cf-export.js
//! canonicalWsdlNamespaces): the WSDL writer allocates xsd1, xsd2, … in namespace URI order; the
//! policy namespaces are declared beside a SOAP binding. Anything not understood is kept as it is.
use std::collections::HashMap;
use std::rc::Rc;

const WSDL_NS: &str = "http://schemas.xmlsoap.org/wsdl/";
const XSD_NS: &str = "http://www.w3.org/2001/XMLSchema";
const POLICY: &[(&str, &str)] = &[
    ("wsp", "http://schemas.xmlsoap.org/ws/2004/09/policy"),
    ("wsu", "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"),
];

struct Attr {
    index: usize,
    space: String,
    name: String,
    eq: String,
    quote: char,
    value: String,
    len: usize,
}
fn attrs(tag: &str) -> Vec<Attr> {
    crate::re!(r#"(\s+)([^\s=<>/'"]+)(\s*=\s*)(?:"([^"]*)"|'([^']*)')"#)
        .captures_iter(tag)
        .map(|c| {
            let m = c.get(0).unwrap();
            let (quote, value) = match c.get(4) {
                Some(v) => ('"', v.as_str()),
                None => ('\'', c.get(5).map_or("", |v| v.as_str())),
            };
            Attr { index: m.start(), space: c[1].to_string(), name: c[2].to_string(), eq: c[3].to_string(), quote, value: value.to_string(), len: m.len() }
        })
        .collect()
}
/// rewrite each attribute by `f(attr) -> Some(new value)`
fn map_attrs(tag: &str, mut f: impl FnMut(&Attr) -> Option<String>) -> String {
    let mut out = String::new();
    let mut last = 0;
    for a in attrs(tag) {
        out.push_str(&tag[last..a.index]);
        match f(&a) {
            Some(v) => out.push_str(&format!("{}{}{}{}{v}{}", a.space, a.name, a.eq, a.quote, a.quote)),
            None => out.push_str(&tag[a.index..a.index + a.len]),
        }
        last = a.index + a.len;
    }
    out.push_str(&tag[last..]);
    out
}
fn is_xmlns(n: &str) -> bool {
    n == "xmlns" || n.starts_with("xmlns:")
}
fn insert_declarations(tag: &str, orig: &[Attr], bindings: &[(String, String)]) -> String {
    let mut result = tag.to_string();
    let mut b: Vec<(String, String)> = bindings.to_vec();
    b.sort();
    b.reverse();
    for (prefix, uri) in b {
        let name = format!("xmlns:{prefix}");
        let at = attrs(&result);
        if at.iter().any(|a| a.name == name) {
            continue;
        }
        let next = at.iter().find(|a| !is_xmlns(&a.name) || a.name > name);
        let offset = match next {
            Some(n) => n.index,
            None => {
                // before the closing `>` or `/>` with the spaces before it
                let end = if result.ends_with("/>") { result.len() - 2 } else { result.len() - 1 };
                result[..end].trim_end().len()
            }
        };
        let sep = next.map(|n| n.space.clone()).or_else(|| orig.last().map(|a| a.space.clone())).unwrap_or_else(|| " ".into());
        result = format!("{}{sep}{name}=\"{uri}\"{}", &result[..offset], &result[offset..]);
    }
    result
}

struct Anc {
    name: String,
    xmlns: Option<String>,
    scope: Rc<HashMap<String, String>>,
    schema: bool,
}

pub fn canonical_wsdl_namespaces(xml: &str) -> String {
    if crate::re!(r"(?i)<!DOCTYPE").is_match(xml) {
        return xml.to_string();
    }
    let markup = crate::re!(r#"(?s)<!--.*?-->|<!\[CDATA\[.*?\]\]>|<\?.*?\?>|<(?:[^>"']|"[^"]*"|'[^']*')*>"#);
    let xsdn = crate::re!(r"\bxsd\d+:");
    let mut ancestors: Vec<Anc> = Vec::new();
    let mut renamed: HashMap<String, String> = HashMap::new();
    let mut previous: Vec<(String, String)> = Vec::new();
    let mut result = String::new();
    let mut last = 0;
    let mut root_seen = false;
    let mut target_namespace: Option<String> = None;
    let mut target_alias: Option<String> = None;
    let mut schema_aliases: Vec<String> = Vec::new();
    for m in markup.find_iter(xml) {
        let mut tag = m.as_str().to_string();
        let parent = ancestors.last();
        let gap = &xml[last..m.start()];
        if !parent.is_some_and(|p| p.schema) && xsdn.is_match(gap) {
            return xml.to_string();
        }
        result.push_str(gap);
        last = m.end();
        let Some(el) = crate::re!(r"^<(/?)([^\s/>!?]+)[\s/>]").captures(&tag) else {
            if !parent.is_some_and(|p| p.schema) && tag.starts_with("<![CDATA[") && xsdn.is_match(&tag) {
                return xml.to_string();
            }
            result.push_str(&tag);
            continue;
        };
        let name = el[2].to_string();
        if !el[1].is_empty() {
            if ancestors.pop().map(|a| a.name) != Some(name) {
                return xml.to_string();
            }
            result.push_str(&tag);
            continue;
        }
        let at = attrs(&tag);
        let ns: HashMap<&str, &str> = at.iter().map(|a| (a.name.as_str(), a.value.as_str())).collect();
        let decls: Vec<&Attr> = at.iter().filter(|a| is_xmlns(&a.name)).collect();
        let scope: Rc<HashMap<String, String>> = match parent {
            Some(p) if decls.is_empty() => p.scope.clone(),
            _ => {
                let mut s = parent.map(|p| (*p.scope).clone()).unwrap_or_default();
                for a in &decls {
                    s.insert(a.name.clone(), a.value.clone());
                }
                Rc::new(s)
            }
        };
        let colon = name.find(':');
        let local = colon.map_or(name.as_str(), |c| &name[c + 1..]);
        let el_ns = scope.get(&colon.map_or("xmlns".to_string(), |c| format!("xmlns:{}", &name[..c]))).cloned();
        let wsdl = scope.get("xmlns").map(String::as_str) == Some(WSDL_NS);
        let tns = scope.get("xmlns:tns").cloned();
        let schema = parent.is_some_and(|p| p.schema)
            || (parent.is_some_and(|p| p.name == "types" && p.xmlns.as_deref() == Some(WSDL_NS)) && local == "schema" && el_ns.as_deref() == Some(XSD_NS));
        if parent.is_none() {
            if root_seen || name != "definitions" || !wsdl || scope.get("xmlns:xsd").map(String::as_str) != Some(XSD_NS) {
                return xml.to_string();
            }
            root_seen = true;
            let mut aliases: Vec<&Attr> = at.iter().filter(|a| crate::re!(r"^xmlns:xsd[1-9]\d*$").is_match(&a.name)).collect();
            aliases.sort_by_key(|a| a.name[9..].parse::<u64>().unwrap_or(0));
            if aliases.iter().enumerate().any(|(i, a)| a.name != format!("xmlns:xsd{}", i + 1) || !crate::re!(r#"^[^&<>\s"']+$"#).is_match(&a.value)) {
                return xml.to_string();
            }
            let uris: Vec<String> = aliases.iter().map(|a| a.value.clone()).collect();
            let mut uniq = uris.clone();
            uniq.sort();
            uniq.dedup();
            if uniq.len() != uris.len() {
                return xml.to_string();
            }
            schema_aliases = aliases.iter().map(|a| a.name[6..].to_string()).collect();
            let sorted = uniq;
            let by_uri: HashMap<&String, String> = sorted.iter().enumerate().map(|(i, u)| (u, format!("xsd{}", i + 1))).collect();
            let mut replacements: HashMap<usize, String> = HashMap::new();
            for (i, a) in aliases.iter().enumerate() {
                if a.value == sorted[i] {
                    continue;
                }
                let old = a.name[6..].to_string();
                previous.push((old.clone(), a.value.clone()));
                renamed.insert(old, by_uri[&a.value].clone());
                replacements.insert(a.index, sorted[i].clone());
            }
            target_namespace = ns.get("targetNamespace").map(|s| s.to_string());
            if target_namespace.is_some() && target_namespace == tns {
                if let Some(p) = uris.iter().position(|u| Some(u) == tns.as_ref()) {
                    target_alias = Some(format!("xsd{}", p + 1));
                }
            }
            let add_policy = ns.get("xmlns:soapbind").copied() == Some("http://schemas.xmlsoap.org/wsdl/soap/");
            if schema_aliases.is_empty() && !add_policy {
                return xml.to_string();
            }
            if at.iter().any(|a| !is_xmlns(&a.name) && (renamed.contains_key(a.name.split(':').next().unwrap_or("")) || xsdn.is_match(&a.value))) {
                return xml.to_string();
            }
            tag = map_attrs(&tag, |a| replacements.get(&a.index).cloned());
            if add_policy {
                let b: Vec<(String, String)> = POLICY.iter().map(|(p, u)| (p.to_string(), u.to_string())).collect();
                tag = insert_declarations(&tag, &at, &b);
            }
        } else if schema && parent.is_some_and(|p| !p.schema) {
            tag = insert_declarations(&tag, &at, &previous);
        } else if schema {
            if let Some(t) = tns.as_ref().filter(|_| local == "element" && el_ns.as_deref() == Some(XSD_NS)) {
                let alias = schema_aliases.iter().find(|al| scope.get(&format!("xmlns:{al}")) == Some(t)).cloned();
                tag = map_attrs(&tag, |a| {
                    let al = alias.as_ref()?;
                    if a.name != "type" || !crate::re!(r"^tns:[\w.-]+$").is_match(&a.value) {
                        return None;
                    }
                    Some(format!("{al}{}", &a.value[3..]))
                });
            }
        } else {
            if let Some(ta) = &target_alias {
                if let Some(v) = ns.get(format!("xmlns:{ta}").as_str()) {
                    if Some(v.to_string()) != target_namespace {
                        return xml.to_string();
                    }
                }
            }
            if renamed.contains_key(name.split(':').next().unwrap_or(""))
                || at.iter().any(|a| a.name.starts_with("xmlns:") && renamed.contains_key(&a.name[6..]) || renamed.contains_key(a.name.split(':').next().unwrap_or("")))
            {
                return xml.to_string();
            }
            let mut unknown = false;
            let qattrs: &[&str] = match name.as_str() {
                "part" => &["element", "type"],
                "input" | "output" | "fault" => &["message"],
                "binding" => &["type"],
                "port" => &["binding"],
                _ => &[],
            };
            tag = map_attrs(&tag, |a| {
                if !xsdn.is_match(&a.value) {
                    return None;
                }
                let q = crate::re!(r"^(xsd\d+):([\w.-]+)$").captures(&a.value);
                if let Some(q) = &q {
                    if wsdl && qattrs.contains(&a.name.as_str()) {
                        let prefix = if target_alias.as_deref() == Some(&q[1]) && tns == target_namespace { Some("tns".to_string()) } else { renamed.get(&q[1]).cloned() };
                        if let Some(p) = prefix {
                            return Some(format!("{p}:{}", &q[2]));
                        }
                    }
                }
                if q.as_ref().is_none_or(|q| renamed.contains_key(&q[1])) {
                    unknown = true;
                }
                None
            });
            if unknown {
                return xml.to_string();
            }
        }
        result.push_str(&tag);
        if !tag.ends_with("/>") {
            ancestors.push(Anc { name, xmlns: scope.get("xmlns").cloned(), scope, schema });
        }
    }
    if root_seen && ancestors.is_empty() {
        result.push_str(&xml[last..]);
        result
    } else {
        xml.to_string()
    }
}
