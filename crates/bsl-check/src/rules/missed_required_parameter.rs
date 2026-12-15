//! MissedRequiredParameter: a call of a method of the same module without one of its required parameters.
use super::usage_write_log_event::slots;
use super::Rule;
use crate::{Diagnostic, Module};
use std::collections::HashMap;

pub static RULE: Rule = Rule { key: "MissedRequiredParameter", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    // name -> (parameter name, is optional)
    let mut sigs: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for f in m.methods() {
        let ps = f
            .params()
            .into_iter()
            .filter_map(|p| p.child_by_field_name("name").map(|n| (m.src(n).to_string(), p.child_by_field_name("def").is_some())))
            .collect();
        sigs.entry(m.src(f.name()).to_lowercase()).or_insert(ps);
    }
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if c.prev_sibling().is_some_and(|p| p.kind() == ".") {
            continue;
        }
        let Some(name) = c.child_by_field_name("name") else { continue };
        let Some(sig) = sigs.get(&m.src(name).to_lowercase()) else { continue };
        let args = c.child_by_field_name("arguments").map(slots).unwrap_or_default();
        let missed: Vec<&str> = sig
            .iter()
            .enumerate()
            .filter(|(i, (_, optional))| !optional && !args.get(*i).is_some_and(|a| a.is_some()))
            .map(|(_, (n, _))| n.as_str())
            .collect();
        if !missed.is_empty() {
            out.push(r.node(m, c, format!("Укажите обязательный параметр '{}'", missed.join("', '"))));
        }
    }
    out
}
