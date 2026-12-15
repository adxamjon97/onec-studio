//! CodeOutOfRegion: module code (variables, methods, statements) outside any `#Область`.
//! Loose files of unknown kind are not checked, as in BSL LS.
use super::{module_type, ModuleType, Rule};
use crate::module::{ancestors, kids, with_semicolon};
use crate::diag::Pos;
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "CodeOutOfRegion", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };
const MSG: &str = "Переместите код в область";

fn is_region(n: Node) -> bool {
    n.kind() == "preprocessor" && n.child(0).is_some_and(|c| c.kind() == "PREPROC_REGION_KEYWORD")
}

fn is_method(n: Node) -> bool {
    matches!(n.kind(), "procedure_definition" | "function_definition")
}

/// Module-level items in source order: what sits in the file or in preprocessor blocks only.
fn module_items(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    for k in kids(n) {
        if k.kind() == "preprocessor" {
            out.extend(module_items(k));
        } else if k.is_named() && k.kind() != "line_comment" && !k.kind().starts_with("PREPROC") {
            out.push(k);
        }
    }
    out
}

fn end(n: Node) -> Node {
    n.next_sibling().filter(|s| matches!(s.kind(), ";" | "empty_statement")).unwrap_or_else(|| with_semicolon(n))
}

fn in_region(n: Node) -> bool {
    ancestors(n).any(is_region)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if module_type(&m.path) == ModuleType::Unknown {
        return vec![];
    }
    let root = m.tree.root_node();
    let items = module_items(root);
    let has_regions = {
        let mut found = false;
        m.walk(|n| found |= is_region(n) && !ancestors(n).any(is_method));
        found
    };
    let range = |a: Node, b: Node| -> (Pos, Pos) { m.span(a, end(b)) };
    let vars: Vec<Node> = items.iter().copied().filter(|n| n.kind() == "var_definition").collect();
    let methods: Vec<Node> = items.iter().copied().filter(|n| is_method(*n)).collect();
    let stmt = |n: &&Node| n.kind().ends_with("_statement") && !matches!(n.kind(), "empty_statement");
    if !has_regions {
        let first_method = methods.first().map(|x| x.start_byte()).unwrap_or(usize::MAX);
        let before: Vec<Node> = items.iter().filter(stmt).copied().filter(|n| n.start_byte() < first_method).collect();
        let after: Vec<Node> = items.iter().filter(stmt).copied().filter(|n| n.start_byte() > first_method).collect();
        let first = if let (Some(a), Some(b)) = (vars.first(), vars.last()) {
            Some(range(*a, *b))
        } else if let (Some(a), Some(b)) = (before.first(), before.last()) {
            Some(range(*a, *b))
        } else if let Some(x) = methods.first() {
            x.child_by_field_name("name").map(|n| m.range(n))
        } else if let (Some(a), Some(b)) = (after.first(), after.last()) {
            Some(range(*a, *b))
        } else {
            None
        };
        return first.map(|rg| vec![r.at(m, rg, MSG)]).unwrap_or_default();
    }
    let mut out = Vec::new();
    for n in &items {
        if in_region(*n) {
            continue;
        }
        match n.kind() {
            "var_definition" => {
                // BSL LS puts the preprocessor lines between two variables into the second one.
                let mut start = m.pos(n.start_position());
                if vars.first() != Some(n) {
                    let mut line = n.start_position().row;
                    while line > 0 {
                        let t = m.line(line - 1).trim();
                        if t.starts_with('#') {
                            let l = m.line(line - 1);
                            start = (line - 1, l.chars().count() - l.trim_start().chars().count());
                        } else if !(t.is_empty() || t.starts_with("//")) {
                            break;
                        }
                        line -= 1;
                    }
                }
                let e = m.pos(end(*n).end_position());
                out.push(r.at(m, (start, e), MSG));
            }
            "procedure_definition" | "function_definition" => {
                if let Some(name) = n.child_by_field_name("name") {
                    out.push(r.node(m, name, MSG));
                }
            }
            "rise_error_statement" | "empty_statement" => {}
            k if k.ends_with("_statement") => out.push(r.at(m, range(*n, *n), MSG)),
            _ => {}
        }
    }
    out
}
