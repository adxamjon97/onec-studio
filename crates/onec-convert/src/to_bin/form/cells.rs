//! Cells of a form record: reading and writing by path, as the rules address them.
use crate::to_bin::brace::{self, br, B};
use crate::tree::parse::Element;

/// A string of the form stream: a line break is CRLF (LF in the XML).
pub fn fs(v: impl AsRef<str>) -> B {
    B::S(v.as_ref().replace('\n', "\r\n"))
}

/// A cell as the rules key it: `{1,0}`, `"text"` (JSON-quoted), `5`.
pub fn ser(v: &B) -> String {
    match v {
        B::L(items) => format!(
            "{{{}}}",
            items.iter().map(ser).collect::<Vec<_>>().join(",")
        ),
        B::S(s) => serde_json::to_string(s).unwrap_or_default(),
        B::B64(b) => format!("[object Object]{b}"),
        B::T(t) => if t == crate::to_bin::brace::HOLE { "undefined".into() } else { t.clone() },
    }
}
/// `ser` of a cell that may be missing (JS `undefined`).
pub fn ser_opt(v: Option<&B>) -> String {
    v.map(ser).unwrap_or_else(|| "undefined".into())
}

/// A cell value as the rules write it ("0", "{1,0}").
pub fn cell_of(s: &str) -> B {
    if s.starts_with('{') {
        brace::parse(s).unwrap_or_else(|_| B::T(s.into()))
    } else {
        B::T(s.into())
    }
}

pub fn get_at<'a>(c: &'a B, path: &[usize]) -> Option<&'a B> {
    let mut a = c;
    for &i in path {
        a = a.list()?.get(i)?;
    }
    Some(a)
}

/// Set a cell; false when a step on the way is not a list.
pub fn set_at(c: &mut B, path: &[usize], v: B) -> bool {
    let Some((&last, head)) = path.split_last() else {
        return false;
    };
    let mut a = c;
    for &i in head {
        match a.list_mut().and_then(|l| l.get_mut(i)) {
            Some(n @ B::L(_)) => a = n,
            _ => return false,
        }
    }
    let Some(l) = a.list_mut() else { return false };
    while l.len() <= last {
        l.push(crate::to_bin::brace::hole());
    }
    l[last] = v;
    true
}

/// The parent block of a cell, created from its default when the record does not have it.
pub fn ensure_parent(c: &mut B, path: &[usize], default: &str) -> bool {
    let parent_path = &path[..path.len().saturating_sub(1)];
    let ok = matches!(get_at(c, parent_path), Some(B::L(p)) if p.first().and_then(|x| x.token()) != Some("0"));
    ok || set_at(c, parent_path, cell_of(default))
}

/// A path from a JSON rule: `[39, 7]`.
pub fn path_of(v: &serde_json::Value) -> Vec<usize> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_u64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default()
}

/// The trimmed text of a child, or of the element itself when `tag` is empty.
pub fn text(el: Option<&Element>, tag: &str) -> String {
    let k = if tag.is_empty() {
        el
    } else {
        el.and_then(|e| e.kid(tag))
    };
    k.map(|k| k.text.trim().to_string()).unwrap_or_default()
}

/// `<Title>` and the like: `{1, n, {"lang", "text"}...}`.
pub fn local_block(el: Option<&Element>) -> B {
    let items: Vec<&Element> = el
        .map(|e| e.kids_named("item").collect())
        .unwrap_or_default();
    let mut out = vec![B::from("1"), B::from(items.len())];
    for i in items {
        out.push(br![
            fs(text(Some(i), "lang")),
            fs(i.kid("content").map(|c| c.text.as_str()).unwrap_or(""))
        ]);
    }
    B::L(out)
}

/// An attribute by its name as written (`xsi:type`) or by its local name.
pub fn attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attrs
        .iter()
        .find(|a| {
            a.name == name
                || (!name.contains(':') && a.local == name && !a.name.starts_with("xmlns"))
        })
        .map(|a| a.value.as_str())
}

/// The first token of a list (the record's version: `c[0]`).
pub fn head(c: &B) -> &str {
    c.list()
        .and_then(|l| l.first())
        .and_then(|x| x.token())
        .unwrap_or("")
}
/// A token cell at an index.
pub fn tok(c: &B, i: usize) -> Option<&str> {
    c.list().and_then(|l| l.get(i)).and_then(|x| x.token())
}
