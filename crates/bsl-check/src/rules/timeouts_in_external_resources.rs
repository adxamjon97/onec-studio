//! TimeoutsInExternalResources: an HTTP/FTP/WS connection or mail profile created without a timeout.
use super::usage_write_log_event::slots;
use super::Rule;
use crate::module::{ancestors, is_statement, named, tokens};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "TimeoutsInExternalResources", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

/// The position of the timeout among the constructor parameters.
fn timeout_slot(t: &str) -> Option<usize> {
    let t = t.to_lowercase();
    let starts = |ps: &[&str]| ps.iter().any(|p| t.starts_with(&p.to_lowercase()));
    if starts(&["WSОпределения", "WSDefinitions"]) {
        Some(4)
    } else if starts(&["FTPСоединение", "FTPConnection"]) {
        Some(6)
    } else if starts(&["ИнтернетПочтовыйПрофиль", "InternetMailProfile"]) || starts(&["HTTPСоединение", "HTTPConnection", "WSПрокси", "WSProxy"]) {
        Some(5)
    } else {
        None
    }
}

/// The value starts with a number or a name (not a string, `Неопределено`, ...).
fn number_or_name(m: &Module, e: Node) -> bool {
    let mut n = e;
    loop {
        n = match n.kind() {
            "expression" => n.named_child(0).unwrap_or(n),
            "binary_expression" => n.child_by_field_name("left").unwrap_or(n),
            _ => break,
        };
        if n == e {
            break;
        }
    }
    match n.kind() {
        "const_expression" => n.named_child(0).is_some_and(|c| c.kind() == "number"),
        "unary_expression" => tokens(n).get(1).is_some_and(|t| t.kind() == "number") || m.src(n).trim_start_matches(['-', '+', ' ']).chars().next().is_some_and(|c| c.is_ascii_digit()),
        "parenthesized_expression" => false,
        _ => true,
    }
}

/// The scope that BSL LS scans for a later `.Таймаут = ...`: a method body or the module body.
fn scope(n: Node) -> Option<Node> {
    ancestors(n).find(|a| matches!(a.kind(), "procedure_definition" | "function_definition" | "source_file"))
}

fn first_property(n: Node) -> Option<Node> {
    if n.kind() == "property" {
        return Some(n);
    }
    named(n).into_iter().find_map(first_property)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["new_expression"]) {
        let Some(t) = n.child_by_field_name("type") else { continue };
        let Some(slot) = timeout_slot(m.src(t)) else { continue };
        if let Some(args) = n.child_by_field_name("arguments") {
            if let Some(Some(e)) = slots(args).get(slot) {
                if number_or_name(m, *e) {
                    continue;
                }
            }
        }
        // `Соединение.Таймаут = 10;` further on.
        let stmt = ancestors(n).find(|a| is_statement(a.kind()));
        let var = stmt
            .filter(|s| s.kind() == "assignment_statement")
            .and_then(|s| s.child_by_field_name("left"))
            .and_then(|l| tokens(l).first().copied())
            .map(|t| m.src(t).to_lowercase())
            .unwrap_or_default();
        let line = n.start_position().row;
        let set_later = scope(n).is_some_and(|sc| {
            let mut found = false;
            let mut stack = vec![sc];
            while let Some(x) = stack.pop() {
                if x.kind() == "assignment_statement" && x.start_position().row > line {
                    if let (Some(l), Some(v)) = (x.child_by_field_name("left"), x.child_by_field_name("right")) {
                        let first = tokens(l).first().map(|t| m.src(*t).to_lowercase()).unwrap_or_default();
                        // The first accessor after the variable: `Соединение.Таймаут`.
                        let prop = first_property(l);
                        let timeout = l.kind() == "property_access"
                            && prop.is_some_and(|p| {
                                let s = m.src(p).to_lowercase();
                                s.starts_with("таймаут") || s.starts_with("timeout")
                            });
                        if first == var && timeout && number_or_name(m, v) {
                            found = true;
                        }
                    }
                }
                let mut c = x.walk();
                stack.extend(x.named_children(&mut c));
            }
            found
        });
        if !set_later {
            out.push(r.node(m, n, "Не указан таймаут при работе с внешним ресурсом"));
        }
    }
    out
}
