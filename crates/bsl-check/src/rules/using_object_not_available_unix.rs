//! UsingObjectNotAvailableUnix: `Новый COMОбъект` / `Новый Почта` without a check for the platform type.
use super::Rule;
use crate::module::{ancestors, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingObjectNotAvailableUnix", kind: "ERROR", severity: "CRITICAL", default_on: true, check };

/// Is the node inside the first branch (Если ... Тогда ...) of an if whose text names a platform type?
fn checked_platform(m: &Module, n: tree_sitter::Node) -> bool {
    let mut child = n;
    for a in ancestors(n) {
        if a.kind() == "if_statement" {
            let stop = kids(a).into_iter().find(|k| matches!(k.kind(), "elseif_clause" | "else_clause" | "ENDIF_KEYWORD"));
            let end = stop.map_or(a.end_byte(), |s| s.start_byte());
            if child.start_byte() < end {
                let text = m.text[a.start_byte()..end].to_lowercase();
                if ["linux_x86", "windows", "macos"].iter().any(|p| text.contains(p)) {
                    return true;
                }
            }
        }
        child = a;
    }
    false
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for n in m.of_kind(&["new_expression"]) {
        let Some(t) = n.child_by_field_name("type") else { continue };
        let name = m.src(t);
        let l = name.to_lowercase();
        if ["comобъект", "comobject", "почта", "mail"].iter().any(|p| l.starts_with(p)) && !checked_platform(m, n) {
            out.push(r.node(m, n, format!("Проверить, что задействованы аналоги \"{name}\" при работе в Unix-клиенте.")));
        }
    }
    out
}
