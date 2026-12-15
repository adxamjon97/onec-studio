//! UsingCancelParameter: `Отказ = Ложь` (or anything but Истина / `Отказ ИЛИ ...`) in a handler with Отказ.
use super::Rule;
use crate::module::{is_name, leaves, with_semicolon};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingCancelParameter", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let cancel = |s: &str| is_name(s, &["Отказ", "Cancel"]);
    for a in m.of_kind(&["assignment_statement"]) {
        let (Some(l), Some(rv)) = (a.child_by_field_name("left"), a.child_by_field_name("right")) else { continue };
        if !cancel(m.src(l)) {
            continue;
        }
        let Some(f) = m.method_of(a) else { continue };
        if !f.params().iter().any(|p| p.child_by_field_name("name").is_some_and(|n| cancel(m.src(n)))) {
            continue;
        }
        let mut toks = Vec::new();
        leaves(rv, &mut |t| toks.push(t));
        let ends_true = toks.last().is_some_and(|t| t.kind() == "TRUE_KEYWORD");
        // `Отказ = Отказ ИЛИ ...`: the top operation is ИЛИ and one operand is Отказ.
        let top = rv.named_child(0).filter(|b| b.kind() == "binary_expression");
        let or_cancel = top.is_some_and(|b| {
            b.child_by_field_name("operator").is_some_and(|o| is_name(m.src(o), &["ИЛИ", "OR"]))
                && toks.iter().any(|t| t.kind() == "identifier" && cancel(m.src(*t)))
        });
        if !ends_true && !or_cancel {
            out.push(r.at(m, m.span(a, with_semicolon(a)), "Не следует присваивать параметру Отказ значение отличное от Истина"));
        }
    }
    out
}
