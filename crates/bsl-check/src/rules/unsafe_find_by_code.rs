//! UnsafeFindByCode: `Справочники.Х.НайтиПоКоду(...)` where the code is not unique in the whole catalog
//! (no uniqueness check, or code series within a parent / owner): it may find another item.
use super::Rule;
use crate::module::is_name;
use crate::types::meta::{for_path, Meta, KINDS};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UnsafeFindByCode", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
const METHOD: &[&str] = &["НайтиПоКоду", "FindByCode"];
const DIRS: &[&str] = &["Catalogs", "ChartsOfCharacteristicTypes", "ChartsOfAccounts"];

/// The text of an XML/EDT property: `<CheckUnique>true</CheckUnique>` or `<checkUnique>true</checkUnique>`.
fn prop<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut lower = name.to_string();
    lower[..1].make_ascii_lowercase();
    [name, lower.as_str()].iter().find_map(|n| {
        let open = format!("<{n}>");
        let i = text.find(&open)? + open.len();
        let j = text[i..].find('<')?;
        Some(text[i..i + j].trim())
    })
}

/// Is the code of this object possibly repeated? None when the object or its properties are not known.
fn unsafe_code(meta: &Meta, dir: &str, name: &str) -> Option<bool> {
    let kind = KINDS.iter().find(|k| k.dir == dir)?;
    let text = std::fs::read_to_string(meta.object_file(kind, name)).ok()?;
    let unique = match prop(&text, "CheckUnique") {
        Some(v) => v == "true",
        // EDT leaves out false values; a dump always has it (an adopted object of an extension does not)
        None if meta.edt => false,
        None => return None,
    };
    let whole = match prop(&text, "CodeSeries") {
        Some(v) => v.starts_with("Whole"),
        None => meta.edt,
    };
    Some(!unique || !whole)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(meta) = for_path(&m.path) else { return out };
    for c in m.of_kind(&["method_call"]) {
        let Some(name) = c.child_by_field_name("name") else { continue };
        if !is_name(m.src(name), METHOD) || !c.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        let Some(chain) = c.parent() else { continue };
        let head = m.text[chain.start_byte()..c.start_byte()].chars().filter(|ch| !ch.is_whitespace()).collect::<String>();
        let parts: Vec<&str> = head.trim_end_matches('.').split('.').collect();
        let [collection, object] = parts[..] else { continue };
        let Some(kind) = KINDS.iter().find(|k| is_name(collection, &[k.collection.0, k.collection.1])) else { continue };
        if !DIRS.contains(&kind.dir) {
            continue;
        }
        if unsafe_code(&meta, kind.dir, object) == Some(true) {
            out.push(r.node(m, name, "Небезопасное использование метода НайтиПоКоду()"));
        }
    }
    out
}
