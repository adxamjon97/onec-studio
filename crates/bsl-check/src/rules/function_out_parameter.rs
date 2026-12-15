//! FunctionOutParameter: a function assigns a parameter passed by reference (an output parameter):
//! a function should return its result, not change its arguments.
use super::Rule;
use crate::module::is_definition;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "FunctionOutParameter", kind: "CODE_SMELL", severity: "MAJOR", default_on: false, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods().into_iter().filter(|f| f.is_function()) {
        let by_ref: Vec<String> = f
            .params()
            .iter()
            .filter(|p| p.child_by_field_name("val").is_none())
            .filter_map(|p| p.child_by_field_name("name"))
            .map(|n| m.src(n).to_lowercase())
            .collect();
        if by_ref.is_empty() {
            continue;
        }
        // The first assignment of each such parameter in the body.
        let mut seen = std::collections::HashSet::new();
        let mut hits: Vec<Node> = Vec::new();
        for s in f.body() {
            crate::module::leaves(s, &mut |l| {
                if l.kind() == "identifier" && is_definition(l) {
                    let k = m.src(l).to_lowercase();
                    if by_ref.contains(&k) && seen.insert(k) {
                        hits.push(l);
                    }
                }
            });
        }
        for h in hits {
            out.push(r.node(m, h, "Параметр функции не должен возвращать значение"));
        }
    }
    out
}
