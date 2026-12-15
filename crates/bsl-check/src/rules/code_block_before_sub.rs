//! CodeBlockBeforeSub: module body statements written before the methods.
use super::Rule;
use crate::module::{ancestors, leaves};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CodeBlockBeforeSub", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let Some(first) = m.methods().into_iter().next() else { return vec![] };
    let start = first.annotations().first().copied().unwrap_or(first.0).start_byte();
    let mut toks = Vec::new();
    leaves(m.tree.root_node(), &mut |l| {
        if l.end_byte() <= start && l.kind() != "line_comment" {
            toks.push(l)
        }
    });
    // The first token of a statement that is not a variable definition.
    let is_code = |l: &tree_sitter::Node| {
        ancestors(*l).any(|a| crate::module::is_statement(a.kind()) && !matches!(a.kind(), "var_definition" | "empty_statement"))
    };
    let Some(a) = toks.iter().position(is_code) else { return vec![] };
    let last = *toks.last().unwrap();
    vec![r.at(m, m.span(toks[a], last), "Необходимо разместить тело модуля после определения методов")]
}
