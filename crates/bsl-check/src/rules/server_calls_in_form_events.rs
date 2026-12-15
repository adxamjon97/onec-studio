//! ServerCallsInFormEvents: a `&НаСервере` method called from `ПриАктивизацииСтроки`/`НачалоВыбора`.
use super::Rule;
use crate::module::{is_directive, is_name};
use crate::{Diagnostic, Module};
use std::collections::HashMap;

pub static RULE: Rule = Rule { key: "ServerCallsInFormEvents", kind: "ERROR", severity: "CRITICAL", default_on: true, check };
const EVENTS: &[&str] = &["приактивизациистроки", "onactivaterow", "началовыбора", "onstartchoice"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // First method of a name wins, as in BSL LS's symbol tree.
    let mut server: HashMap<String, bool> = HashMap::new();
    for f in m.methods() {
        let d = f.annotations().into_iter().filter(|a| is_directive(m, *a)).next_back();
        let at_server = d.is_some_and(|a| is_name(m.src(a).trim_start_matches('&').trim(), &["НаСервере", "AtServer"]));
        server.entry(m.src(f.name()).to_lowercase()).or_insert(at_server);
    }
    let mut out = Vec::new();
    for n in m.of_kind(&["method_call"]) {
        if n.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        let Some(f) = m.method_of(n) else { continue };
        let fname = m.src(f.name()).to_lowercase();
        if !EVENTS.iter().any(|e| fname.ends_with(e)) {
            continue;
        }
        let Some(name) = n.child_by_field_name("name") else { continue };
        let name = m.src(name);
        if server.get(&name.to_lowercase()).copied().unwrap_or(false) {
            out.push(r.node(m, n, format!("В событиях ПриАктивизацииСтроки и НачалоВыбора не должно быть вызовов серверных процедур. Процедура \"{name}\" выполняется на сервере, что может привести к проблемам.")));
        }
    }
    out
}
