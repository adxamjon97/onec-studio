//! DeprecatedCurrentDate: `ТекущаяДата()` instead of `ТекущаяДатаСеанса()`.
use super::{find_method::named_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DeprecatedCurrentDate", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["ТекущаяДата", "CurrentDate"])
        .into_iter()
        .filter(|(_, global)| *global)
        .map(|(n, _)| r.node(m, n, "Используйте \"ТекущаяДатаСеанса\" вместо устаревшего \"ТекущаяДата\""))
        .collect()
}
