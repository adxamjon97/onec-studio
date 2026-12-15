//! GetFormMethod: `ПолучитьФорму` (use `ОткрытьФорму` with parameters).
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "GetFormMethod", kind: "ERROR", severity: "MAJOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    mark_calls(m, r, &["ПолучитьФорму", "GetForm"], true, true, "Не рекомендуемое использование метода ПолучитьФорму")
}
