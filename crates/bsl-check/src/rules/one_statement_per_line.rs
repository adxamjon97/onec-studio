//! OneStatementPerLine: a second statement on the same line.
use super::Rule;
use crate::module::{is_statement, with_semicolon};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "OneStatementPerLine", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut prev_line = usize::MAX;
    m.walk(|n| {
        let k = n.kind();
        if k == "preprocessor" || k == "empty_statement" || n.is_error() {
            prev_line = usize::MAX;
            return;
        }
        if !is_statement(k) || k == "var_definition" || k == "label_statement" {
            return;
        }
        let line = n.start_position().row;
        if line == prev_line {
            out.push(r.at(m, m.span(n, with_semicolon(n)), "Перенесите выражение на новую строку"));
        }
        prev_line = line;
    });
    out
}
