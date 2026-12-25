//! TransferringParametersBetweenClientAndServer: a parameter of a `&НаСервере` (`&НаСервереБезКонтекста`)
//! method without `Знач`, never assigned in it, while a `&НаКлиенте` method of the module calls it directly:
//! the value travels back to the client for nothing.
use super::Rule;
use crate::module::{is_definition, is_directive, is_name, kids, var_refs};
use crate::{Diagnostic, Module};
use std::collections::{HashMap, HashSet};

pub static RULE: Rule = Rule { key: "TransferringParametersBetweenClientAndServer", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Client,
    Server,
    Other,
}

fn side(m: &Module, f: &crate::module::Method) -> Side {
    let d = f.annotations().into_iter().filter(|a| is_directive(m, *a)).next_back();
    let Some(d) = d else { return Side::Other };
    let t = m.src(d).trim_start_matches('&').trim();
    if is_name(t, &["НаКлиенте", "AtClient"]) {
        Side::Client
    } else if is_name(t, &["НаСервере", "AtServer", "НаСервереБезКонтекста", "AtServerNoContext"]) {
        Side::Server
    } else {
        Side::Other
    }
}

/// Module variables with `&НаКлиенте` (lower case names).
fn client_module_vars(m: &Module) -> HashSet<String> {
    let mut out = HashSet::new();
    for d in m.of_kind(&["var_definition"]) {
        if m.method_of(d).is_some() {
            continue;
        }
        let client = kids(d).into_iter().chain(d.prev_named_sibling()).any(|k| {
            k.kind() == "annotation" && is_name(m.src(k).trim_start_matches('&').trim(), &["НаКлиенте", "AtClient"])
        });
        if !client {
            continue;
        }
        for v in kids(d).into_iter().filter(|k| k.kind() == "variable_spec") {
            if let Some(n) = v.child_by_field_name("name") {
                out.insert(m.src(n).to_lowercase());
            }
        }
    }
    out
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let methods = m.methods();
    // the first method of a name, as in BSL LS's symbol tree
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (i, f) in methods.iter().enumerate() {
        by_name.entry(m.src(f.name()).to_lowercase()).or_insert(i);
    }
    // server methods called directly from client methods
    let mut called: HashSet<usize> = HashSet::new();
    for n in m.of_kind(&["method_call"]) {
        if n.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        let Some(from) = m.method_of(n) else { continue };
        if side(m, &from) != Side::Client {
            continue;
        }
        let Some(name) = n.child_by_field_name("name") else { continue };
        if let Some(i) = by_name.get(&m.src(name).to_lowercase()) {
            called.insert(*i);
        }
    }
    let cached: HashSet<String> = crate::settings::list(RULE.key, "cachedValueNames", &[]).into_iter().map(|s| s.to_lowercase()).collect();
    let client_vars = if cached.is_empty() { HashSet::new() } else { client_module_vars(m) };
    let mut out = Vec::new();
    for (i, f) in methods.iter().enumerate() {
        if !called.contains(&i) || side(m, f) != Side::Server {
            continue;
        }
        for p in f.params() {
            if p.child_by_field_name("val").is_some() {
                continue;
            }
            let Some(name) = p.child_by_field_name("name") else { continue };
            let low = m.src(name).to_lowercase();
            if cached.contains(&low) && client_vars.contains(&low) {
                continue;
            }
            if var_refs(m, f.0, m.src(name)).into_iter().any(is_definition) {
                continue;
            }
            out.push(r.node(m, name, format!("Установите модификатор \"Знач\" для параметра {} метода {}", m.src(name), m.src(f.name()))));
        }
    }
    out
}
