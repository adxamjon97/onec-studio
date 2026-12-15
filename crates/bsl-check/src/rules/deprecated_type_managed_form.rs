//! DeprecatedTypeManagedForm: `Тип("УправляемаяФорма")` (since 8.3.14 - `ФормаКлиентскогоПриложения`).
use super::{find_method::named_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DeprecatedTypeManagedForm", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["Тип", "Type"])
        .into_iter()
        .filter(|(_, g)| *g)
        .filter_map(|(n, _)| {
            let args = n.parent()?.child_by_field_name("arguments")?;
            let inner = &m.src(args)[1..m.src(args).len() - 1];
            let s = inner.trim().to_lowercase();
            (s == "\"управляемаяформа\"" || s == "\"managedform\"").then(|| {
                // BSL LS marks the argument list without the brackets.
                let a = args.child(1)?;
                let b = args.child(args.child_count() - 2)?;
                Some(r.at(m, m.span(a, b), "Замените устаревшее использование типа \"УправляемаяФорма\""))
            })?
        })
        .collect()
}
