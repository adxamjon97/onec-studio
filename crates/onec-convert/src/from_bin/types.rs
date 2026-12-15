//! A type description `{"Pattern",{"S",10,1},{"#",id},...}` as the lines of `<Type>` (port of
//! v8-form-export.js typeXml / typeLines, MIT, v8conv).
use super::{esc, OptVal, Val};
use crate::to_bin::brace::B;
use crate::to_bin::tables::table;

fn is_uuid(s: &str) -> bool {
    crate::re!(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").is_match(s)
}

pub(crate) fn platform(part: &str, id: &str) -> Option<String> {
    table("typeTables").get(part)?.get(id)?.as_str().map(str::to_string)
}
fn namespace(name: &str) -> String {
    table("typeTables")
        .get("namespaces")
        .and_then(|n| n.get(name))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// `<v8:Type>`/`<v8:TypeSet>` of a type id: the object's own types first, then the platform's.
fn named_entry(id: &str, type_name: &dyn Fn(&str) -> Option<String>, entry: &Entry) -> Option<(String, String)> {
    if let Some(own) = entry(id) {
        return Some(own);
    }
    let name = type_name(id).or_else(|| platform("platform", id));
    if let Some(set) = platform("sets", id) {
        return Some(("v8:TypeSet".into(), set));
    }
    match name {
        Some(n) if n.starts_with("cfg:DefinedType.") || n.starts_with("cfg:Characteristic.") => Some(("v8:TypeSet".into(), n)),
        Some(n) => Some(("v8:Type".into(), n)),
        None => None,
    }
}

/// The lines of `<tag>` (indented by `depth`) for a type pattern; `None` when the pattern is not
/// understood. `unresolved`: a type of a configuration the file is not in is dropped and an empty
/// description becomes a string of that length (Designer's export).
pub fn type_lines(
    pattern: Option<&B>,
    type_name: &dyn Fn(&str) -> Option<String>,
    depth: usize,
    tag: &str,
    unresolved: Option<&str>,
) -> Option<Vec<String>> {
    type_lines_with(pattern, type_name, &|_| None, depth, tag, unresolved)
}

/// A type's own `[v8:Type|v8:TypeSet|v8:TypeId, value]` by its id, before the names (opts.typeEntry).
pub type Entry<'a> = dyn Fn(&str) -> Option<(String, String)> + 'a;

/// [`type_lines`] with the entries of a configuration's types (v8-form-export.js typeLines with typeEntry).
pub fn type_lines_with(
    pattern: Option<&B>,
    type_name: &dyn Fn(&str) -> Option<String>,
    entry: &Entry,
    depth: usize,
    tag: &str,
    unresolved: Option<&str>,
) -> Option<Vec<String>> {
    let p = pattern?.list()?;
    if p.first().s() != "Pattern" || !p[0].is_s() {
        return None;
    }
    let tabs = |d: usize| "\t".repeat(d);
    let mut lines = Vec::new();
    if p.len() == 1 {
        lines.push(format!("{}<{tag}/>", tabs(depth)));
        return Some(lines);
    }
    let (mut num, mut strq, mut date, mut binary) = (None, None, None, None);
    let mut types: Vec<(String, String)> = Vec::new();
    let mut sets: Vec<(String, String)> = Vec::new();
    for t in &p[1..] {
        let l = t.items();
        let get = |i: usize| l.get(i).map(|x| x.t().to_string());
        match l.first().s() {
            "S" => {
                types.push(("v8:Type".into(), "xs:string".into()));
                strq = Some((get(1).unwrap_or_else(|| "0".into()), if get(2).as_deref() == Some("0") { "Fixed" } else { "Variable" }));
            }
            "N" => {
                types.push(("v8:Type".into(), "xs:decimal".into()));
                num = Some((get(1).unwrap_or_else(|| "0".into()), get(2).unwrap_or_else(|| "0".into()), if get(3).as_deref() == Some("1") { "Nonnegative" } else { "Any" }));
            }
            "B" => types.push(("v8:Type".into(), "xs:boolean".into())),
            "R" if l.len() == 1
                || (l.len() == 3 && get(1).is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit())) && matches!(get(2).as_deref(), Some("0" | "1"))) =>
            {
                types.push(("v8:Type".into(), "xs:base64Binary".into()));
                binary = Some((get(1).unwrap_or_else(|| "0".into()), if get(2).as_deref() == Some("0") { "Fixed" } else { "Variable" }));
            }
            "L" => types.push(("v8:Type".into(), "v8:Null".into())),
            "D" => {
                types.push(("v8:Type".into(), "xs:dateTime".into()));
                date = Some(match l.get(1).s() {
                    "D" => "Date",
                    "T" => "Time",
                    _ => "DateTime",
                });
            }
            "#" => {
                let id = get(1).unwrap_or_default().to_lowercase();
                if !is_uuid(&id) {
                    return None;
                }
                let e = named_entry(&id, type_name, entry).unwrap_or(("v8:TypeId".into(), id));
                if e.0 == "v8:TypeSet" { sets.push(e) } else { types.push(e) }
            }
            _ => return None,
        }
    }
    if let Some(len) = unresolved {
        if types.iter().any(|e| e.0 == "v8:TypeId") {
            types.retain(|e| e.0 != "v8:TypeId");
            if types.is_empty() && sets.is_empty() && len != "none" {
                types.push(("v8:Type".into(), "xs:string".into()));
                strq = Some((len.to_string(), "Variable"));
            }
        }
    }
    if types.is_empty() && sets.is_empty() {
        lines.push(format!("{}<{tag}/>", tabs(depth)));
        return Some(lines);
    }
    lines.push(format!("{}<{tag}>", tabs(depth)));
    let d = depth + 1;
    let (named, by_id): (Vec<_>, Vec<_>) = types.into_iter().partition(|e| e.0 != "v8:TypeId");
    for (t, v) in named.iter().chain(by_id.iter()).chain(sets.iter()) {
        lines.push(format!("{}<{t}{}>{}</{t}>", tabs(d), namespace(v), esc(v)));
    }
    let mut q = |name: &str, fields: Vec<(&str, String)>| {
        lines.push(format!("{}<{name}>", tabs(d)));
        for (k, v) in fields {
            lines.push(format!("{}<{k}>{}</{k}>", tabs(d + 1), esc(&v)));
        }
        lines.push(format!("{}</{name}>", tabs(d)));
    };
    if let Some((digits, frac, sign)) = num {
        q("v8:NumberQualifiers", vec![("v8:Digits", digits), ("v8:FractionDigits", frac), ("v8:AllowedSign", sign.into())]);
    }
    if let Some((len, allowed)) = strq {
        q("v8:StringQualifiers", vec![("v8:Length", len), ("v8:AllowedLength", allowed.into())]);
    }
    if let Some(f) = date {
        q("v8:DateQualifiers", vec![("v8:DateFractions", f.into())]);
    }
    if let Some((len, allowed)) = binary {
        q("v8:BinaryDataQualifiers", vec![("v8:Length", len), ("v8:AllowedLength", allowed.into())]);
    }
    lines.push(format!("{}</{tag}>", tabs(depth)));
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_bin::brace::parse;

    #[test]
    fn string_and_number() {
        let p = parse(r#"{"Pattern",{"S",10,1},{"N",15,2,1}}"#).unwrap();
        let l = type_lines(Some(&p), &|_| None, 1, "Type", None).unwrap();
        assert_eq!(l[0], "\t<Type>");
        assert_eq!(l[1], "\t\t<v8:Type>xs:string</v8:Type>");
        assert_eq!(l[2], "\t\t<v8:Type>xs:decimal</v8:Type>");
        assert!(l.contains(&"\t\t\t<v8:AllowedSign>Nonnegative</v8:AllowedSign>".to_string()));
        assert!(l.contains(&"\t\t\t<v8:Length>10</v8:Length>".to_string()));
        let own = parse(r##"{"Pattern",{"#",0a1b2c3d-0000-0000-0000-000000000001}}"##).unwrap();
        let l = type_lines(Some(&own), &|_| Some("cfg:CatalogRef.X".into()), 0, "Type", None).unwrap();
        assert_eq!(l[1], "\t<v8:Type>cfg:CatalogRef.X</v8:Type>");
    }
}
