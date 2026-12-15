//! A record of a configuration's stream: where its name block is, its shape, and reading its cells
//! (v8-cf-export.js headPath, recordOf, signature, at, S, present).
use crate::to_bin::brace::B;
use serde_json::Value;

pub const NIL: &str = "00000000-0000-0000-0000-000000000000";

pub fn is_uuid(s: &str) -> bool {
    crate::to_bin::cf::tree::is_uuid(s)
}
pub fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// JS S(y): a value as the brace text the rules key on.
pub fn sv(y: &B) -> String {
    match y {
        B::L(l) => {
            let mut out = String::from("{");
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&sv(x));
            }
            out.push('}');
            out
        }
        B::S(s) => serde_json::to_string(s).unwrap_or_default(),
        B::B64(_) => "#b64".into(),
        B::T(t) => t.clone(),
    }
}
/// S of a value that may be missing (`undefined`).
pub fn so(y: Option<&B>) -> String {
    y.map_or_else(|| "undefined".into(), sv)
}
/// A token's text: JS `typeof v === 'string'`.
pub fn tok(v: Option<&B>) -> Option<&str> {
    match v {
        Some(B::T(t)) => Some(t),
        _ => None,
    }
}
/// `{s}`: the text of a string.
pub fn st(v: Option<&B>) -> Option<&str> {
    match v {
        Some(B::S(s)) => Some(s),
        _ => None,
    }
}
pub fn list(v: Option<&B>) -> Option<&Vec<B>> {
    match v {
        Some(B::L(l)) => Some(l),
        _ => None,
    }
}
/// JS isGroup: {uuid, n, item×n}.
pub fn is_group(v: &B) -> bool {
    let Some(l) = v.list() else { return false };
    matches!(l.first(), Some(B::T(t)) if is_uuid(t))
        && matches!(l.get(1), Some(B::T(n)) if is_digits(n) && n.parse::<usize>().ok() == Some(l.len() - 2))
}

/// A record: an object's (its stream) or a member's (inside a group, or in its own stream).
#[derive(Clone)]
pub struct Rec<'a> {
    pub root: &'a B,
    pub nb: &'a [B],
    pub sig: String,
    pub id: String,
    pub name: String,
    pub kind: String,
    /// the member's type as XML, once known (fill values check it)
    pub type_xml: Option<String>,
}

/// The chain of lists from `tree` down to the name block of `id` (or of any id).
pub fn head_path<'a>(tree: &'a B, id: Option<&str>) -> Option<Vec<&'a B>> {
    fn walk<'a>(v: &'a B, id: Option<&str>, path: &mut Vec<&'a B>) -> bool {
        let Some(l) = v.list() else { return false };
        path.push(v);
        if let (Some(B::L(h)), Some(B::S(_))) = (l.get(1), l.get(2)) {
            if h.len() == 3 && matches!(tok(h.first()), Some("1" | "0")) && tok(h.get(1)).is_some_and(is_digits) {
                let got = match &h[2] {
                    B::T(t) | B::S(t) => t.to_lowercase(),
                    B::B64(_) => "[object Object]".into(),
                    B::L(_) => sv(&h[2]).to_lowercase(),
                };
                if match id {
                    Some(i) => got == i,
                    None => is_uuid(&got),
                } {
                    return true;
                }
            }
        }
        for x in l {
            if walk(x, id, path) {
                return true;
            }
        }
        path.pop();
        false
    }
    let mut path = Vec::new();
    walk(tree, id, &mut path).then_some(path)
}

/// The key of a record's rules: its chain from the item root to the name block.
pub fn signature(chain: &[&B], start: usize) -> String {
    if chain.len() < start + 2 {
        return String::new();
    }
    chain[start + 1..chain.len() - 1]
        .iter()
        .map(|a| {
            let l = a.items();
            format!("{}/{}", l.first().map(js_str).unwrap_or_else(|| "undefined".into()), l.len())
        })
        .collect::<Vec<_>>()
        .join(">")
}
/// JS String(x) of a cell.
pub fn js_str(x: &B) -> String {
    match x {
        B::T(t) => t.clone(),
        B::S(_) | B::B64(_) => "[object Object]".into(),
        B::L(l) => l.iter().map(js_str).collect::<Vec<_>>().join(","),
    }
}
use super::super::Val;

pub fn record_of<'a>(tree: &'a B, id: Option<&str>, in_group: bool) -> Option<Rec<'a>> {
    let chain = head_path(tree, id)?;
    let (mut root, mut start) = (tree, 0);
    if in_group && chain.len() >= 2 {
        for k in (0..=chain.len() - 2).rev() {
            if is_group(chain[k]) {
                root = chain[k + 1];
                start = k + 1;
                break;
            }
        }
    }
    let nb = chain[chain.len() - 1].items();
    Some(Rec {
        root,
        nb,
        sig: signature(&chain, start),
        id: id.map(str::to_string).unwrap_or_else(|| nb.get(1).and_then(|h| h.items().get(2)).map(js_str).unwrap_or_default()),
        name: st(nb.get(2)).unwrap_or("").to_string(),
        kind: String::new(),
        type_xml: None,
    })
}

/// The value at ".1.2" of the record; "@ps:<id>" a property state, "@belong", "@eco" of the name block.
pub fn at<'a>(rec: &Rec<'a>, path: &str) -> Option<&'a B> {
    let nb = rec.nb;
    if let Some(id) = path.strip_prefix("@ps:") {
        let n: usize = tok(nb.get(6)).filter(|t| is_digits(t))?.parse().ok()?;
        for q in 0..n {
            if tok(nb.get(7 + 2 * q)) == Some(id) {
                return nb.get(8 + 2 * q);
            }
        }
        return None;
    }
    if path == "@belong" || path == "@eco" {
        if !tok(nb.get(5)).is_some_and(is_digits) || !tok(nb.get(6)).is_some_and(is_digits) {
            return None;
        }
        if path == "@belong" {
            return nb.get(5);
        }
        let k = 7 + 2 * tok(nb.get(6))?.parse::<usize>().ok()?;
        return nb.get(k);
    }
    at_path(rec.root, path)
}
/// ".1.2" into a value.
pub fn at_path<'a>(root: &'a B, path: &str) -> Option<&'a B> {
    let mut v = root;
    for p in path.split('.').skip(1) {
        let l = v.list()?;
        v = l.get(p.parse::<usize>().ok()?)?;
    }
    Some(v)
}
/// S(at(rec, path)), "undefined" when missing.
pub fn sat(rec: &Rec, path: &str) -> String {
    so(at(rec, path))
}
pub fn belong<'a>(rec: &Rec<'a>) -> Option<&'a B> {
    at(rec, "@belong")
}

fn strs(v: Option<&Value>) -> Vec<&str> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// Is the property in the record (rule.presence)?
pub fn present(rule: &Value, rec: &Rec) -> bool {
    let Some(pr) = rule.get("presence").filter(|p| p.is_object()) else { return true };
    present_by(pr, rec)
}
fn present_by(pr: &Value, rec: &Rec) -> bool {
    let Some(path) = pr.get("path").and_then(Value::as_str).filter(|p| !p.is_empty()) else { return true };
    if let Some(adopted) = pr.get("adopted").filter(|a| a.is_object()) {
        if let Some(own) = belong(rec) {
            if sv(own) != "0" {
                return present_by(adopted, rec);
            }
        }
    }
    let present = strs(pr.get("present"));
    if let Some(bel) = pr.get("belong").filter(|b| b.is_array()) {
        let bel = strs(Some(bel));
        let b = if path != "@belong" { belong(rec) } else { None };
        if let Some(b) = b {
            if bel.contains(&sv(b).as_str()) {
                return true;
            }
        }
        if b.is_none() && rec.nb.len() <= 5 && bel.contains(&"0") {
            return true;
        }
    }
    let v = at(rec, path);
    if v.map(sv).as_deref() == Some("4") && path.starts_with("@ps:") && (present.contains(&"2") || present.contains(&"3")) {
        return true;
    }
    if v.is_none() && path == "@belong" && present.contains(&"0") {
        return true;
    }
    if present.contains(&so(v).as_str()) {
        return true;
    }
    pr.get("any").and_then(Value::as_array).is_some_and(|any| {
        any.iter().any(|x| {
            let p = x.get(0).and_then(Value::as_str).unwrap_or("");
            let d = x.get(1).and_then(Value::as_str).unwrap_or("");
            at(rec, p).is_some_and(|w| sv(w) != d)
        })
    })
}
