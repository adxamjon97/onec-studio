//! MissingVariablesDescription: a module variable with no comment above it or after it on its line.
use super::Rule;
use crate::module::{ancestors, kids};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "MissingVariablesDescription", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

/// A comment right above `n` (annotations and comments between them may come in between),
/// or at the end of its last line.
fn described(m: &Module, d: Node) -> bool {
    let end_line = d.end_position().row;
    // `Перем А; // описание`: the comment may come after the `;`.
    let mut s = d.next_sibling();
    while let Some(x) = s {
        if x.start_position().row != end_line {
            break;
        }
        if x.kind() == "line_comment" {
            return true;
        }
        s = x.next_sibling();
    }
    let mut line = d.start_position().row;
    let mut p = d.prev_sibling();
    while let Some(x) = p {
        if x.end_position().row + 1 != line {
            return false;
        }
        match x.kind() {
            "line_comment" => return true,
            // OneScript annotations (`&Идентификатор`) the grammar does not know come as an error node.
            "ERROR" if m.src(x).starts_with('&') => {
                if kids(x).iter().any(|k| k.kind() == "line_comment") {
                    return true;
                }
                line = x.start_position().row;
                p = x.prev_sibling();
            }
            "preprocessor" if kids(x).iter().any(|k| k.kind() == "annotation") => {
                line = x.start_position().row;
                p = x.prev_sibling();
            }
            _ => return false,
        }
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for d in m.of_kind(&["var_definition"]) {
        if ancestors(d).any(|a| matches!(a.kind(), "procedure_definition" | "function_definition")) || described(m, d) {
            continue;
        }
        for spec in kids(d).into_iter().filter(|k| k.kind() == "variable_spec") {
            let end = spec.next_sibling().filter(|s| s.kind() == "EXPORT_KEYWORD").unwrap_or(spec);
            out.push(r.at(m, m.span(spec, end), "Добавьте описание переменной"));
        }
    }
    out
}
