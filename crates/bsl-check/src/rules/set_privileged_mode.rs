//! SetPrivilegedMode: `УстановитьПривилегированныйРежим(Истина)` (switching it off is fine).
use super::{find_method::named_calls, useless_ternary_operator::bool_const, Rule};
use crate::module::named;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "SetPrivilegedMode", kind: "SECURITY_HOTSPOT", severity: "MAJOR", default_on: true, check };

/// The single argument of a call, if it is the boolean constant.
pub fn single_bool(call: tree_sitter::Node) -> Option<bool> {
    let args = named(call.child_by_field_name("arguments")?);
    if args.len() != 1 {
        return None;
    }
    bool_const(args[0])
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    named_calls(m, &["УстановитьПривилегированныйРежим", "SetPrivilegedMode"])
        .into_iter()
        .filter(|(n, g)| *g && single_bool(n.parent().unwrap()) != Some(false))
        .map(|(n, _)| r.node(m, n, "Проверьте установку привилегированного режима"))
        .collect()
}
