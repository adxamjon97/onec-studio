//! GlobalContextMethodCollision8312: a module method named like a global method added in 8.3.12
//! (`ПроверитьБит`, `ПобитовоеИ`...).
use super::Rule;
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "GlobalContextMethodCollision8312", kind: "ERROR", severity: "BLOCKER", default_on: true, check };
const NAMES: &[&str] = &[
    "ПроверитьБит", "ПроверитьПоБитовойМаске", "УстановитьБит", "ПобитовоеИ", "ПобитовоеИли", "ПобитовоеНе", "ПобитовоеИНе",
    "ПобитовоеИсключительноеИли", "ПобитовыйСдвигВлево", "ПобитовыйСдвигВправо", "CheckBit", "CheckByBitMask", "SetBit",
    "BitwiseAnd", "BitwiseOr", "BitwiseNot", "BitwiseAndNot", "BitwiseXor", "BitwiseShiftLeft", "BitwiseShiftRight",
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.methods()
        .into_iter()
        .filter(|f| is_name(m.src(f.name()), NAMES))
        .map(|f| r.node(m, f.name(), format!("Метод \"{}\" должен быть удален или переименован", m.src(f.name()))))
        .collect()
}
