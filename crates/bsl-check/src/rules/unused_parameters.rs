//! UnusedParameters (OneScript): a parameter the method never mentions.
use super::Rule;
use crate::module::{is_statement, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UnusedParameters", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        let name = m.src(f.name()).to_lowercase();
        if name == "присозданииобъекта" || name == "onobjectcreate" {
            continue;
        }
        let ks = kids(f.0);
        if !ks.iter().any(|k| is_statement(k.kind()) || k.kind() == "preprocessor" || k.is_error()) {
            continue;
        }
        let after = ks.iter().position(|k| k.kind() == "parameters").map_or(0, |p| p + 1);
        let body = &ks[after..];
        let mut used = std::collections::HashSet::new();
        for b in body {
            crate::module::leaves(*b, &mut |l| {
                if matches!(l.kind(), "identifier" | "property") {
                    used.insert(m.src(l).to_lowercase());
                }
            });
        }
        for p in f.params() {
            if let Some(n) = p.child_by_field_name("name") {
                if !used.contains(&m.src(n).to_lowercase()) {
                    out.push(r.node(m, n, format!("Уберите неиспользуемый параметр \"{}\"", m.src(n))));
                }
            }
        }
    }
    out
}
