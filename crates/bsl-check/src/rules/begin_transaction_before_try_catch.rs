//! BeginTransactionBeforeTryCatch: `НачатьТранзакцию()` must be right before `Попытка`.
use super::stmt_stream::{events, global_call_name, Ev};
use super::Rule;
use crate::module::{is_name, with_semicolon};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "BeginTransactionBeforeTryCatch", kind: "ERROR", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Метод 'НачатьТранзакцию' должен быть за пределами блока 'Попытка-Исключение' непосредственно перед оператором 'Попытка'";

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut begin: Option<tree_sitter::Node> = None;
    let mut flush = |b: &mut Option<tree_sitter::Node>| {
        if let Some(s) = b.take() {
            out.push(r.at(m, m.span(s, with_semicolon(s)), MSG));
        }
    };
    for e in events(m) {
        let s = match e {
            Ev::Stmt(s) => s,
            Ev::Preproc(_) => {
                flush(&mut begin);
                continue;
            }
            _ => continue,
        };
        if s.kind() == "try_statement" {
            begin = None;
            continue;
        }
        flush(&mut begin);
        if global_call_name(m, s).is_some_and(|n| is_name(n, &["НачатьТранзакцию", "BeginTransaction"])) {
            begin = Some(s);
        }
    }
    flush(&mut begin);
    out
}
