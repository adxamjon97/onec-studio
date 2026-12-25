//! CompareWithBoolean: `Флаг = Истина` where `Флаг` is surely a Boolean.
use super::Rule;
use crate::module::{is_definition, is_name, tokens, var_refs};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "CompareWithBoolean", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn unwrap(n: Node) -> Node {
    let mut n = n;
    while matches!(n.kind(), "expression" | "parenthesized_expression") {
        match n.named_children(&mut n.walk()).find(|k| k.kind() != "line_comment") {
            Some(k) => n = k,
            None => break,
        }
    }
    n
}

/// `Перем Имя;` outside methods.
fn module_var(m: &Module, name: &str) -> bool {
    m.of_kind(&["var_definition"]).into_iter().filter(|d| m.method_of(*d).is_none()).any(|d| {
        crate::module::kids(d).into_iter().filter(|k| k.kind() == "variable_spec").any(|v| {
            v.child_by_field_name("name").is_some_and(|x| m.src(x).to_lowercase() == name.to_lowercase())
        })
    })
}

fn literal(n: Node) -> bool {
    let n = unwrap(n);
    n.kind() == "const_expression" && n.named_child(0).is_some_and(|c| c.kind() == "boolean")
}

/// The value is a Boolean for sure (depth limits the look through variables).
fn boolean(m: &Module, n: Node, depth: u8) -> bool {
    let n = unwrap(n);
    match n.kind() {
        "const_expression" => literal(n),
        "binary_expression" => n.child_by_field_name("operator").is_some_and(|o| {
            matches!(m.src(o), "=" | "<>" | "<" | ">" | "<=" | ">=") || is_name(m.src(o), &["И", "ИЛИ", "AND", "OR"])
        }),
        "unary_expression" => n.child_by_field_name("operator").is_some_and(|o| is_name(m.src(o), &["НЕ", "NOT"])),
        // A local variable whose every assignment is a Boolean.
        "identifier" if depth > 0 => {
            let Some(f) = m.method_of(n) else { return false };
            if f.params().iter().any(|p| p.child_by_field_name("name").is_some_and(|x| m.src(x).to_lowercase() == m.src(n).to_lowercase())) {
                return false;
            }
            let mut defs: Vec<Node> = var_refs(m, f.0, m.src(n)).into_iter().filter(|r| is_definition(*r)).collect();
            // a module variable (`Перем Флаг;`): its assignments in the whole module
            if defs.is_empty() && module_var(m, m.src(n)) {
                defs = var_refs(m, m.tree.root_node(), m.src(n)).into_iter().filter(|r| is_definition(*r)).collect();
            }
            !defs.is_empty()
                && defs.iter().all(|d| d.parent().and_then(|a| a.child_by_field_name("right")).is_some_and(|r| boolean(m, r, depth - 1)))
        }
        _ => false,
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let typed = crate::types::infer::boolean_comparisons(m);
    for n in m.of_kind(&["binary_expression"]) {
        if !n.child_by_field_name("operator").is_some_and(|o| matches!(m.src(o), "=" | "<>")) {
            continue;
        }
        let (Some(l), Some(rt)) = (n.child_by_field_name("left"), n.child_by_field_name("right")) else { continue };
        let redundant = if literal(l) { literal(rt) || boolean(m, rt, 2) } else { literal(rt) && boolean(m, l, 2) };
        // or the types (descriptions of parameters, metadata attributes, assignments) say it is Булево
        let by_type = !redundant && typed.contains(&(n.start_byte(), n.end_byte()));
        if redundant || by_type {
            let ts = tokens(l);
            // found by the type of `Объект.Реквизит`: BSL LS marks from the last `.Реквизит`
            let a = if by_type { ts.iter().rev().find(|t| t.kind() == ".").copied().unwrap_or(ts[0]) } else { ts[0] };
            let b = *tokens(rt).last().unwrap();
            out.push(r.at(m, m.span(a, b), "Избегайте сравнения с булевой константой \"Истина\"/\"Ложь\""));
        }
    }
    out
}
