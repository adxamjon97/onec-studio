//! DisableSafeMode: `УстановитьБезопасныйРежим(Ложь)`, `УстановитьОтключениеБезопасногоРежима(Истина)`.
use super::{find_method::named_calls, set_privileged_mode::single_bool, Rule};
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DisableSafeMode", kind: "VULNERABILITY", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["УстановитьБезопасныйРежим", "SetSafeMode", "УстановитьОтключениеБезопасногоРежима", "SetSafeModeDisabled"])
        .into_iter()
        .filter(|(n, g)| {
            let enabled = is_name(m.src(*n), &["УстановитьБезопасныйРежим", "SetSafeMode"]);
            *g && single_bool(n.parent().unwrap()) != Some(enabled)
        })
        .map(|(n, _)| r.node(m, n, "Проверьте отключение безопасного режима"))
        .collect()
}
