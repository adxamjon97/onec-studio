//! UsingHardcodeSecretInformation: a password written in the code as a string literal.
use super::Rule;
use crate::module::{ancestors, is_name, is_statement, named, tokens, with_semicolon};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "UsingHardcodeSecretInformation", kind: "VULNERABILITY", severity: "CRITICAL", default_on: true, check };
const MSG: &str = "Используется хранение конфиденциальной информации в коде";
const WORDS: &[&str] = &["Пароль", "Password"];

fn secret(text: &str) -> bool {
    is_name(&text.replace(['"', ' '], ""), WORDS)
}

/// A one-line string literal with something other than `*` in it.
fn filled(m: &Module, s: Node) -> bool {
    let t = m.src(s);
    s.kind() == "string" && !t.contains('\n') && t.len() > 2 && !t[1..t.len() - 1].chars().all(|c| c == '*')
}

/// The literal `n` starts with.
fn starts_with_filled(m: &Module, n: Node) -> bool {
    tokens(n).first().and_then(|t| t.parent()).is_some_and(|s| filled(m, s) && s.start_byte() == n.start_byte())
}

/// `n` is just one literal.
fn only_filled(m: &Module, n: Node) -> bool {
    let mut n = n;
    while matches!(n.kind(), "expression" | "const_expression") && n.named_child_count() == 1 {
        n = n.named_child(0).unwrap();
    }
    filled(m, n)
}

fn assignment(n: Node) -> Option<Node> {
    ancestors(n).find(|a| a.kind() == "assignment_statement")
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["assignment_statement", "method_call", "new_expression"]) {
        match n.kind() {
            "assignment_statement" => {
                let (Some(left), Some(right)) = (n.child_by_field_name("left"), n.child_by_field_name("right")) else { continue };
                if !only_filled(m, right) {
                    continue;
                }
                let first = tokens(left).first().is_some_and(|t| is_name(m.src(*t), WORDS));
                // `Данные.Пароль = ...`, `Данные["Пароль"] = ...`: the last accessor only.
                let last = left.kind() == "property_access"
                    && named(left).last().is_some_and(|a| match a.kind() {
                        "property" => secret(m.src(*a)),
                        "index" => tokens(*a).len() == 3 && secret(m.src(*a)),
                        _ => false,
                    });
                if first || last {
                    out.push(r.node(m, n, MSG));
                }
            }
            "method_call" => {
                let Some(name) = n.child_by_field_name("name") else { continue };
                if !is_name(m.src(name), &["Вставить", "Insert"]) {
                    continue;
                }
                let args = n.child_by_field_name("arguments").map(named).unwrap_or_default();
                if args.len() > 1 && secret(m.src(args[0])) && starts_with_filled(m, args[1]) {
                    if let Some(s) = ancestors(n).find(|a| is_statement(a.kind())) {
                        out.push(r.at(m, m.span(s, with_semicolon(s)), MSG));
                    }
                }
            }
            _ => {
                let Some(t) = n.child_by_field_name("type") else { continue };
                let t = m.src(t).to_lowercase();
                let args = n.child_by_field_name("arguments").map(named).unwrap_or_default();
                if args.is_empty() {
                    continue;
                }
                let conn = ["ftpсоединение", "ftpconnection", "httpсоединение", "httpconnection"].iter().any(|p| t.contains(p));
                let keyed = ["структура", "structure", "соответствие", "map"].iter().any(|p| t.contains(p));
                let hit = if conn {
                    args.len() >= 4 && starts_with_filled(m, args[3])
                } else if keyed {
                    m.src(args[0]).split(',').enumerate().any(|(i, k)| secret(k) && args.get(i + 1).is_some_and(|a| starts_with_filled(m, *a)))
                } else {
                    false
                };
                if hit {
                    if let Some(a) = assignment(n) {
                        out.push(r.node(m, a, MSG));
                    }
                }
            }
        }
    }
    out
}
