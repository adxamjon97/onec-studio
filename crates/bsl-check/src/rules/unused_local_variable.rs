//! UnusedLocalVariable: a variable (module `Перем`, local `Перем`, or one created by assignment)
//! that is only ever assigned.
use super::Rule;
use crate::module::{ancestors, is_definition, kids, var_refs};
use crate::{Diagnostic, Module};
use std::collections::HashSet;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UnusedLocalVariable", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn in_method(n: Node) -> Option<Node> {
    ancestors(n).find(|a| matches!(a.kind(), "procedure_definition" | "function_definition"))
}

fn used(m: &Module, scope: Node, name: &str) -> bool {
    var_refs(m, scope, name).iter().any(|r| !is_definition(*r))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let root = m.tree.root_node();
    let mut out = Vec::new();
    let msg = |n: &str| format!("Удалите неиспользуемую переменную {n}");
    // Module variables.
    let mut module_vars: HashSet<String> = HashSet::new();
    for d in m.of_kind(&["var_definition"]) {
        if in_method(d).is_some() {
            continue;
        }
        for spec in kids(d).into_iter().filter(|k| k.kind() == "variable_spec") {
            let Some(name) = spec.child_by_field_name("name") else { continue };
            let export = spec.child_by_field_name("export").is_some()
                || spec.next_sibling().is_some_and(|s| s.kind() == "EXPORT_KEYWORD");
            let key = m.src(name).to_lowercase();
            if !module_vars.insert(key) || export {
                continue;
            }
            if !used(m, root, m.src(name)) {
                out.push(r.node(m, name, msg(m.src(name))));
            }
        }
    }
    // Local variables of methods, declared or created by assignment.
    for f in m.methods() {
        let mut known: HashSet<String> = module_vars.clone();
        for p in f.params() {
            if let Some(n) = p.child_by_field_name("name") {
                known.insert(m.src(n).to_lowercase());
            }
        }
        let mut cands: Vec<Node> = Vec::new();
        let mut stack = vec![f.0];
        let mut nodes = Vec::new();
        while let Some(x) = stack.pop() {
            nodes.push(x);
            let mut c = x.walk();
            let ks: Vec<Node> = x.named_children(&mut c).collect();
            stack.extend(ks.into_iter().rev());
        }
        for x in nodes {
            let name = if x.kind() == "var_statement" {
                let mut c = x.walk();
                let names: Vec<Node> = x.children_by_field_name("var_name", &mut c).collect();
                for n in names {
                    if known.insert(m.src(n).to_lowercase()) {
                        cands.push(n);
                    }
                }
                continue;
            } else if x.kind() == "identifier" && is_definition(x) {
                x
            } else {
                continue;
            };
            if known.insert(m.src(name).to_lowercase()) {
                cands.push(name);
            }
        }
        for n in cands {
            if !used(m, f.0, m.src(n)) {
                out.push(r.node(m, n, msg(m.src(n))));
            }
        }
    }
    // Variables created by assignment in the module body.
    let mut known = module_vars;
    let mut body: Vec<Node> = Vec::new();
    let mut stack = vec![root];
    while let Some(x) = stack.pop() {
        if matches!(x.kind(), "procedure_definition" | "function_definition") {
            continue;
        }
        if x.kind() == "identifier" && is_definition(x) {
            body.push(x);
        }
        let mut c = x.walk();
        let ks: Vec<Node> = x.named_children(&mut c).collect();
        stack.extend(ks.into_iter().rev());
    }
    for n in body {
        if known.insert(m.src(n).to_lowercase()) && !used(m, root, m.src(n)) {
            out.push(r.node(m, n, msg(m.src(n))));
        }
    }
    out.sort_by_key(|d| d.range);
    out
}
