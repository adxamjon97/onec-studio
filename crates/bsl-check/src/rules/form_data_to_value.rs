//! FormDataToValue: `ДанныеФормыВЗначение` in a method with the form context.
use super::{find_method::named_calls, Rule};
use crate::module::{is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "FormDataToValue", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["ДанныеФормыВЗначение", "FormDataToValue"])
        .into_iter()
        .filter(|(n, g)| {
            !*g || m.method_of(*n).is_some_and(|meth| {
                !meth.annotations().iter().any(|a| {
                    is_name(
                        m.src(*a).trim_start_matches('&'),
                        &["НаСервереБезКонтекста", "AtServerNoContext", "НаКлиентеНаСервереБезКонтекста", "AtClientAtServerNoContext"],
                    )
                })
            })
        })
        .map(|(n, _)| r.node(m, n, "Не рекомендуемое использование метода ДанныеФормыВЗначение"))
        .collect()
}
