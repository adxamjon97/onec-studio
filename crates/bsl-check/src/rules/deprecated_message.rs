//! DeprecatedMessage: `Сообщить()` (use `ОбщегоНазначения.СообщитьПользователю` / `СообщениеПользователю`).
use super::{find_method::mark_calls, Rule};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "DeprecatedMessage", kind: "CODE_SMELL", severity: "MINOR", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    mark_calls(m, r, &["Сообщить", "Message"], true, false, "Не следует использовать устаревший метод \"Сообщить\"")
}
