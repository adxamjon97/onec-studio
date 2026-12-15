//! UsingExternalCodeTools: `ВнешниеОбработки.Создать(...)`, `РасширенияКонфигурации.Создать()` and the like.
use super::Rule;
use crate::module::{is_name, kids};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "UsingExternalCodeTools", kind: "SECURITY_HOTSPOT", severity: "CRITICAL", default_on: true, check };

const MANAGERS: &[&str] = &["ВнешниеОбработки", "ExternalDataProcessors", "ВнешниеОтчеты", "ExternalReports", "РасширенияКонфигурации", "ConfigurationExtensions"];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // `Менеджер.Создать(...)`: a call whose chain starts with the manager.
    for c in m.of_kind(&["method_call"]) {
        let Some(name) = c.child_by_field_name("name") else { continue };
        let t = m.src(name).to_lowercase();
        if !["создать", "create", "подключить", "connect"].iter().any(|p| t.starts_with(p)) {
            continue;
        }
        let Some(ce) = c.parent().filter(|p| p.kind() == "call_expression") else { continue };
        let mut root = kids(ce)[0];
        while root.kind() == "access" {
            root = kids(root)[0];
        }
        if root.kind() == "identifier" && is_name(m.src(root), MANAGERS) {
            // A statement `X.Создать();` or an expression.
            let n = if ce.parent().is_some_and(|p| p.kind() == "call_statement") { ce.parent().unwrap() } else { ce };
            out.push(r.node(m, n, "Запрещено использование возможности выполнения внешнего кода"));
        }
    }
    out
}
