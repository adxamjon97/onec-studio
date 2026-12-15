//! DeprecatedFind: `Найти()` (since 8.3.6 - `СтрНайти()`).
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DeprecatedFind", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    mark_calls(m, r, &["Найти", "Find"], true, false, "Используйте \"СтрНайти\" вместо устаревшего \"Найти\"")
}
