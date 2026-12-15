//! MissingCodeTryCatchEx: an empty `Исключение` part.
use super::Rule;
use crate::module::{is_statement, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "MissingCodeTryCatchEx", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for t in m.of_kind(&["try_statement"]) {
        let ks = kids(t);
        let Some(e) = ks.iter().position(|k| k.kind() == "EXCEPT_KEYWORD") else { continue };
        if !ks[e + 1..].iter().any(|k| is_statement(k.kind()) || k.kind() == "preprocessor") {
            out.push(r.node(m, ks[e], "Отсутствует код в блоке \"Исключение\""));
        }
    }
    out
}
