//! UseSystemInformation: `Новый СистемнаяИнформация` (off by default).
use super::Rule;
use crate::module::is_name;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UseSystemInformation", kind: "SECURITY_HOTSPOT", severity: "CRITICAL", default_on: false, check };

/// The type name of `Новый Тип(...)` or `Новый("Тип", ...)`.
pub fn new_type<'a>(m: &'a Module, n: tree_sitter::Node) -> Option<String> {
    if let Some(t) = n.child_by_field_name("type") {
        let s = m.src(t);
        return Some(s.trim_matches('"').to_string());
    }
    None
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    m.of_kind(&["new_expression", "new_expression_method"])
        .into_iter()
        .filter(|n| new_type(m, *n).is_some_and(|t| is_name(&t, &["СистемнаяИнформация", "SystemInfo"])))
        .map(|n| r.node(m, n, "Избавьтесь от использования объекта `СистемнаяИнформация`"))
        .collect()
}
