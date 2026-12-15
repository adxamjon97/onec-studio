//! IsInRoleMethod: `РольДоступна` checked without `ПривилегированныйРежим`.
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};
use std::collections::HashSet;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "IsInRoleMethod", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Для проверки прав доступа в коде следует использовать метод ПравоДоступа";
const IS_IN_ROLE: &[&str] = &["РольДоступна", "IsInRole"];
const PRIVILEGED: &[&str] = &["ПривилегированныйРежим", "PrivilegedMode"];

/// The name of a global call `Имя(...)`.
fn global_call<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

/// The condition of an `Если`/`ИначеЕсли`.
fn condition(n: Node) -> Option<Node> {
    let mut c = n.walk();
    let found = n.children(&mut c).find(|k| k.kind() == "expression");
    found
}

fn descendants(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        out.push(x);
        let mut c = x.walk();
        let ks: Vec<Node> = x.children(&mut c).collect();
        stack.extend(ks.into_iter().rev());
    }
    out
}

/// Plain variable names used in `n`.
fn variables<'a>(_m: &'a Module, n: Node<'a>) -> Vec<Node<'a>> {
    descendants(n)
        .into_iter()
        .filter(|x| x.kind() == "identifier" && x.parent().is_some_and(|p| p.kind() == "expression"))
        .collect()
}

fn reported(m: &Module, cond: Node, at: Node, privileged: &HashSet<String>) -> bool {
    if variables(m, cond).iter().any(|v| privileged.contains(m.src(*v))) {
        return false;
    }
    // The next global call after `at` in the condition.
    let next = descendants(cond).into_iter().filter(|x| x.start_byte() >= at.end_byte()).find_map(|x| global_call(m, x));
    !next.is_some_and(|name| is_name(name, PRIVILEGED))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut role: HashSet<String> = HashSet::new();
    let mut privileged: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for n in m.nodes() {
        match n.kind() {
            "if_statement" | "elseif_clause" => {
                let Some(cond) = condition(n) else { continue };
                for v in variables(m, cond) {
                    if role.contains(m.src(v)) && reported(m, cond, v, &privileged) {
                        out.push(r.node(m, v, MSG));
                    }
                }
            }
            "assignment_statement" => {
                if let Some(l) = n.child_by_field_name("left") {
                    role.remove(m.src(l));
                    privileged.remove(m.src(l));
                }
            }
            "method_call" => {
                let Some(name) = global_call(m, n) else { continue };
                let root = ancestors(n).find(|a| matches!(a.kind(), "assignment_statement" | "if_statement" | "elseif_clause"));
                let left = |a: Node| a.child_by_field_name("left").map(|l| m.src(l).to_string());
                if is_name(name, IS_IN_ROLE) {
                    match root {
                        Some(a) if a.kind() == "assignment_statement" => role.extend(left(a)),
                        Some(i) => {
                            if let Some(cond) = condition(i).filter(|c| c.start_byte() <= n.start_byte() && n.end_byte() <= c.end_byte()) {
                                if reported(m, cond, n, &privileged) {
                                    out.push(r.node(m, n, MSG));
                                }
                            }
                        }
                        None => {}
                    }
                } else if is_name(name, PRIVILEGED) {
                    if let Some(a) = ancestors(n).find(|a| a.kind() == "assignment_statement") {
                        privileged.extend(left(a));
                    }
                }
            }
            _ => {}
        }
    }
    out
}
