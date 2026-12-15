//! OSUsersMethod: `ПользователиОС()`.
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "OSUsersMethod", kind: "SECURITY_HOTSPOT", severity: "CRITICAL", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    mark_calls(m, r, &["ПользователиОС", "OSUsers"], true, false, "Проверить потенциально вредоносное использование метода ПользователиОС")
}
