//! RewriteMethodParameter: a `Знач` parameter overwritten before its value is used.
use super::Rule;
use crate::module::{is_definition, var_refs};
use crate::{Diagnostic, Module};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "RewriteMethodParameter", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// The assignment that throws the passed value away, if any.
fn overwritten<'a>(refs: &[Node<'a>]) -> Option<Node<'a>> {
    let first = *refs.first()?;
    if !is_definition(first) {
        return None;
    }
    let assign = first.parent()?;
    if let Some(next) = refs.get(1) {
        if assign.start_byte() <= next.start_byte() && next.end_byte() <= assign.end_byte() {
            // `П = П;` keeps the value: look further. `П = Ф(П);` uses it.
            let right = assign.child_by_field_name("right")?;
            let only = right.kind() == "expression" && right.named_child_count() == 1 && right.named_child(0) == Some(*next);
            return if only && refs.len() > 2 { overwritten(&refs[2..]) } else { None };
        }
    }
    Some(first)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in m.methods() {
        for p in f.params() {
            if p.child_by_field_name("val").is_none() {
                continue;
            }
            let Some(name) = p.child_by_field_name("name") else { continue };
            let refs = var_refs(m, f.0, m.src(name));
            if let Some(d) = overwritten(&refs) {
                out.push(r.node(m, d, format!("Параметр {} перезаписывается без использования", m.src(name))));
            }
        }
    }
    out
}
