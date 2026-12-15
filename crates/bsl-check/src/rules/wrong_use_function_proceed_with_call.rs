//! WrongUseFunctionProceedWithCall: `ПродолжитьВызов()` outside a method with `&Вместо`.
use super::{find_method::named_calls, Rule};
use crate::module::{is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "WrongUseFunctionProceedWithCall", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["ПродолжитьВызов", "ProceedWithCall"])
        .into_iter()
        .filter(|(n, g)| {
            *g && m.method_of(*n).is_some_and(|f| {
                f.annotations().iter().filter(|a| {
                    let t = m.src(**a).trim_start_matches('&');
                    let name = t.split('(').next().unwrap_or("").trim();
                    is_name(name, &["Вместо", "Around"])
                }).count() != 1
            })
        })
        .map(|(n, _)| r.node(m, n, "Использовать функцию ПродолжитьВызов() можно только в расширениях и только в методах с аннотацией &Вместо."))
        .collect()
}
