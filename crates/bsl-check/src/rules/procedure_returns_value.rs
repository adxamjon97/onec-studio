//! ProcedureReturnsValue: `Возврат Значение` in a procedure.
use super::Rule;

use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ProcedureReturnsValue", kind: "ERROR", severity: "BLOCKER", default_on: true, check };

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["return_statement"])
        .into_iter()
        .filter(|s| s.child_by_field_name("result").is_some() && m.method_of(*s).is_some_and(|f| !f.is_function()))
        .map(|s| r.node(m, s, "Процедура содержит \"Возврат\" со значением"))
        .collect()
}
