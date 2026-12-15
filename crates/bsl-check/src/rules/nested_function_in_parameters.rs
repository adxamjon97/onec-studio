//! NestedFunctionInParameters: a multi-line call whose parameters are computed by other calls.
use super::Rule;
use crate::module::{is_name, kids, named};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "NestedFunctionInParameters", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };
const ALLOWED: &[&str] = &["НСтр", "NStr", "ПредопределенноеЗначение", "PredefinedValue"];

fn empty_args(args: Option<Node>) -> bool {
    args.map_or(true, |a| named(a).is_empty() && !kids(a).iter().any(|k| k.kind() == "," || k.kind() == "omitted_argument"))
}

fn forbidden(m: &Module, n: Node) -> bool {
    match n.kind() {
        "method_call" => {
            let global = n.prev_sibling().map_or(true, |p| p.kind() != ".");
            let name = n.child_by_field_name("name").map_or("", |x| m.src(x));
            if !global || !ALLOWED.iter().any(|a| name.to_lowercase().starts_with(&a.to_lowercase())) {
                return true;
            }
        }
        "new_expression" | "new_expression_method" if !empty_args(n.child_by_field_name("arguments")) => return true,
        _ => {}
    }
    kids(n).into_iter().any(|k| forbidden(m, k))
}

fn nested(m: &Module, whole: Node, args: Option<Node>) -> bool {
    if whole.start_position().row == whole.end_position().row || empty_args(args) {
        return false;
    }
    let args = args.unwrap();
    let ps = named(args);
    ps.iter().any(|p| forbidden(m, *p)) && ps.iter().any(|p| p.end_position().row > p.start_position().row)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for c in m.of_kind(&["method_call"]) {
        if nested(m, c, c.child_by_field_name("arguments")) {
            let name = c.child_by_field_name("name").unwrap();
            out.push(r.node(m, name, format!("Уберите инициализацию параметров метода \"{}\" вложенными методами", m.src(name))));
        }
    }
    for c in m.of_kind(&["new_expression", "new_expression_method"]) {
        if nested(m, c, c.child_by_field_name("arguments")) {
            match c.child_by_field_name("type").filter(|t| t.kind() == "identifier") {
                Some(t) => out.push(r.node(m, t, format!("Уберите инициализацию параметров конструктора \"{}\" вложенными методами", m.src(t)))),
                None => out.push(r.node(m, c.child(0).unwrap(), "Уберите инициализацию параметров конструктора вложенными методами")),
            }
        }
    }
    let _ = is_name;
    out.sort_by_key(|d| d.range);
    out
}
