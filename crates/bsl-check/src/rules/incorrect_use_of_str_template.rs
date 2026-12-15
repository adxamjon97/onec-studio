//! IncorrectUseOfStrTemplate: `СтрШаблон` whose `%N` do not match the parameters passed.
use super::usage_write_log_event::slots;
use super::Rule;
use crate::module::{ancestors, is_name, is_statement, kids};
use crate::{Diagnostic, Module};
use fancy_regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "IncorrectUseOfStrTemplate", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn params() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?<!%)%(?:(10|[1-9])(?!\d)|\((10|[1-9])\))").unwrap())
}
fn wrong_numbers() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?<!%)%(?:(1[1-9]\d*|[2-9]\d+|0|10\d+)(?!\d)|\((1[1-9]\d*|[2-9]\d+|0|10\d+)\))").unwrap())
}

fn global_name<'a>(m: &'a Module, n: Node) -> Option<&'a str> {
    if n.kind() != "method_call" || n.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    n.child_by_field_name("name").map(|x| m.src(x))
}

fn single(n: Node) -> Node {
    let mut n = n;
    while n.kind() == "expression" && n.named_child_count() == 1 {
        n = n.named_child(0).unwrap();
    }
    n
}

fn string_of(m: &Module, n: Node) -> Option<String> {
    let n = single(n);
    let s = (n.kind() == "const_expression").then(|| n.named_child(0)).flatten().filter(|c| c.kind() == "string")?;
    let t = m.src(s);
    (t.len() > 2).then(|| t[1..t.len() - 1].to_string())
}

/// The template: a literal, a variable set to a literal by an earlier statement, or `НСтр("...")`.
fn template(m: &Module, arg: Node, full: bool) -> Option<String> {
    if let Some(s) = string_of(m, arg) {
        return Some(s);
    }
    let n = single(arg);
    // `Имя` or `Имя.Поле`: BSL LS goes by the first name only, on both sides.
    let var = match n.kind() {
        "identifier" => Some(n),
        "property_access" | "access" => n.child(0).and_then(|a| if a.kind() == "identifier" { Some(a) } else { a.child(0) }).filter(|i| i.kind() == "identifier"),
        _ => None,
    };
    if let (true, Some(n)) = (full, var) {
        let stmt = ancestors(n).find(|a| is_statement(a.kind()))?;
        let block = stmt.parent()?;
        let before: Vec<Node> = kids(block).into_iter().filter(|s| is_statement(s.kind()) && s.end_byte() <= stmt.start_byte()).collect();
        for s in before.iter().rev() {
            if s.kind() == "assignment_statement" {
                let left = s.child_by_field_name("left")?;
                let first = if left.kind() == "identifier" { Some(left) } else { left.child(0).and_then(|a| a.child(0)).filter(|i| i.kind() == "identifier") };
                if first.is_some_and(|f| m.src(f).to_lowercase() == m.src(n).to_lowercase()) {
                    if let Some(v) = s.child_by_field_name("right").and_then(|r| string_of(m, r)) {
                        return Some(v);
                    }
                }
            }
        }
        return None;
    }
    if global_name(m, n).is_some_and(|x| is_name(x, &["НСтр", "NStr"])) {
        let a = n.child_by_field_name("arguments").map(slots)?;
        return a.first().copied().flatten().and_then(|f| template(m, f, true));
    }
    None
}

fn mismatch(t: &str, used: usize) -> bool {
    let re = params();
    let found: Vec<usize> = re
        .captures_iter(t)
        .filter_map(|c| c.ok())
        .filter_map(|c| c.get(1).or_else(|| c.get(2)).and_then(|g| g.as_str().parse().ok()))
        .collect();
    let matches = !found.is_empty();
    let various = matches && {
        let set: HashSet<usize> = found.iter().copied().collect();
        found.iter().any(|i| *i > used) || (1..=used).any(|i| !set.contains(&i))
    };
    (matches && used == 0) || (!matches && used > 0) || various || wrong_numbers().is_match(t).unwrap_or(false)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if !global_name(m, c).is_some_and(|x| is_name(x, &["СтрШаблон", "StrTemplate"])) {
            continue;
        }
        let Some(args) = c.child_by_field_name("arguments").map(slots) else { continue };
        let Some(Some(first)) = args.first().copied() else { continue };
        let Some(t) = template(m, first, true) else { continue };
        let used = args.len() - 1;
        if mismatch(&t, used) && mismatch(&t.replace("%%", ""), used) {
            out.push(r.node(m, c, "Исправьте передачу параметров при вызове метода \"СтрШаблон\""));
        }
    }
    out
}
