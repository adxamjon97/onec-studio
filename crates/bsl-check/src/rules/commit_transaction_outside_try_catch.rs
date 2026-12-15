//! CommitTransactionOutsideTryCatch: `ЗафиксироватьТранзакцию()` must be the last statement of `Попытка`.
use super::stmt_stream::{events, global_call_name, Ev};
use super::Rule;
use crate::module::with_semicolon;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "CommitTransactionOutsideTryCatch", kind: "ERROR", severity: "MAJOR", default_on: true, check };
const MSG: &str = "Метод 'ЗафиксироватьТранзакцию' должен идти последним в блоке 'Попытка' перед оператором 'Исключение'";

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut commit: Option<tree_sitter::Node> = None;
    let mut flush = |b: &mut Option<tree_sitter::Node>| {
        if let Some(s) = b.take() {
            out.push(r.at(m, m.span(s, with_semicolon(s)), MSG));
        }
    };
    for e in events(m) {
        match e {
            Ev::Except => commit = None,
            Ev::MethodEnd | Ev::Preproc(_) => flush(&mut commit),
            Ev::Stmt(s) => {
                flush(&mut commit);
                if s.kind() == "try_statement" {
                    continue;
                }
                if global_call_name(m, s).is_some() {
                    let t = m.src(s).to_lowercase();
                    if t.contains("зафиксироватьтранзакцию") || t.contains("committransaction") {
                        commit = Some(s);
                    }
                }
            }
        }
    }
    flush(&mut commit);
    out
}
