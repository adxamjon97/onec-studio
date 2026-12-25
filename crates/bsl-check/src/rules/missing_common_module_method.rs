//! MissingCommonModuleMethod: `ОбщийМодуль.Метод(...)` (also `ОбщегоНазначения.ОбщийМодуль("Имя").Метод(...)`)
//! where the common module has no such method, or has it without `Экспорт`. Only within a configuration.
use super::Rule;
use crate::module::{ancestors, is_name};
use crate::types::meta::for_path;
use crate::{Diagnostic, Module};
use std::collections::HashSet;

pub static RULE: Rule = Rule { key: "MissingCommonModuleMethod", kind: "ERROR", severity: "MAJOR", default_on: true, check };

/// `ОбщегоНазначения.ОбщийМодуль("Имя").` / `ОбщегоНазначенияКлиент.ОбщийМодуль("Имя").`: the name.
fn by_name(head: &str) -> Option<&str> {
    let (owner, rest) = head.split_once('.')?;
    if !is_name(owner, &["ОбщегоНазначения", "ОбщегоНазначенияКлиент", "ОбщегоНазначенияСервер", "ОбщегоНазначенияКлиентСервер"]) {
        return None;
    }
    let rest = rest.strip_suffix(").")?;
    let (f, arg) = rest.split_once('(')?;
    if !is_name(f, &["ОбщийМодуль", "CommonModule"]) {
        return None;
    }
    let arg = arg.strip_prefix('"')?.strip_suffix('"')?;
    arg.chars().all(|c| c.is_alphanumeric() || c == '_').then_some(arg)
}

/// Names a method declares itself: its parameters and the variables it assigns or defines.
fn locals(m: &Module, method: tree_sitter::Node) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = vec![method];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "parameter" => out.extend(n.child_by_field_name("name").map(|x| m.src(x).to_lowercase())),
            "assignment_statement" => {
                if let Some(l) = n.child_by_field_name("left").filter(|l| l.kind() == "identifier") {
                    out.insert(m.src(l).to_lowercase());
                }
            }
            _ => {}
        }
        let mut c = n.walk();
        stack.extend(n.named_children(&mut c));
    }
    // `Перем Имя;` of the method and of the module
    for d in m.of_kind(&["var_definition", "var_statement"]) {
        let mut c = d.walk();
        for v in d.children_by_field_name("var_name", &mut c) {
            out.insert(m.src(v).to_lowercase());
        }
    }
    out
}

/// `ОбщийМодуль.Метод(...)`: the module's name as written (not a variable or parameter of that name).
pub(crate) fn common_module_of_call(m: &Module, c: tree_sitter::Node) -> Option<String> {
    if !c.prev_sibling().is_some_and(|p| p.kind() == ".") {
        return None;
    }
    let chain = c.parent()?;
    let head: String = m.text[chain.start_byte()..c.start_byte()].chars().filter(|ch| !ch.is_whitespace()).collect();
    if let Some(n) = by_name(&head) {
        return Some(n.to_string());
    }
    let n = head.trim_end_matches('.');
    if n.is_empty() || !n.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let method = ancestors(c).find(|a| matches!(a.kind(), "procedure_definition" | "function_definition"));
    if method.is_some_and(|f| locals(m, f).contains(&n.to_lowercase())) {
        return None;
    }
    Some(n.to_string())
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(meta) = for_path(&m.path) else { return out };
    let this = std::path::Path::new(&m.path);
    for c in m.of_kind(&["method_call"]) {
        let Some(name) = c.child_by_field_name("name") else { continue };
        let Some(module) = common_module_of_call(m, c) else { continue };
        let Some(cm) = meta.common(&module) else { continue };
        let lname = m.src(name).to_lowercase();
        let exported = cm.exports.iter().any(|e| e.name.to_lowercase() == lname);
        if exported {
            continue;
        }
        let exists = cm.methods.contains(&lname);
        if exists {
            // a call of its own method from the module itself
            let own = this.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()).is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(&module));
            if !own {
                out.push(r.node(m, name, format!("Исправьте обращение к закрытому, неэкспортному методу {} общего модуля {module}", m.src(name))));
            }
        } else if !cm.adopted {
            out.push(r.node(m, name, format!("Метод {} общего модуля {module} не существует", m.src(name))));
        }
    }
    out
}
