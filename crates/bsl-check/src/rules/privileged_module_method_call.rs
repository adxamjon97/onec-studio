//! PrivilegedModuleMethodCall: a call of an export method of a privileged common module (it runs without
//! access checks: check what it is given); with `validateNestedCalls` (default) — also the calls of its own
//! methods inside the privileged module.
use super::missing_common_module_method::common_module_of_call;
use super::Rule;
use crate::types::meta::for_path;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "PrivilegedModuleMethodCall", kind: "VULNERABILITY", severity: "MAJOR", default_on: true, check };

fn message(name: &str) -> String {
    format!("Проверьте обращение к методу {name} привилегированного модуля")
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(meta) = for_path(&m.path) else { return out };
    // this module itself, when it is a privileged common module
    let p = std::path::Path::new(&m.path);
    let dir = if meta.edt { p.parent() } else { p.parent().and_then(|x| x.parent()) };
    let own = dir
        .filter(|d| d.parent().and_then(|x| x.file_name()).is_some_and(|f| f == "CommonModules"))
        .and_then(|d| d.file_name())
        .map(|f| f.to_string_lossy().to_string())
        .and_then(|n| meta.common(&n))
        .filter(|c| c.privileged);
    let nested = crate::settings::current().param(r.key, "validateNestedCalls").and_then(|v| v.as_bool()).unwrap_or(true);
    let own_methods: std::collections::HashSet<String> = m.methods().iter().map(|f| m.src(f.name()).to_lowercase()).collect();
    for c in m.of_kind(&["method_call"]) {
        let Some(name) = c.child_by_field_name("name") else { continue };
        let lname = m.src(name).to_lowercase();
        if !c.prev_sibling().is_some_and(|x| x.kind() == ".") {
            if own.is_some() && nested && own_methods.contains(&lname) {
                out.push(r.node(m, name, message(m.src(name))));
            }
            continue;
        }
        let Some(module) = common_module_of_call(m, c) else { continue };
        let Some(cm) = meta.common(&module).filter(|c| c.privileged) else { continue };
        if cm.exports.iter().any(|e| e.name.to_lowercase() == lname) {
            out.push(r.node(m, name, message(m.src(name))));
        }
    }
    out
}
