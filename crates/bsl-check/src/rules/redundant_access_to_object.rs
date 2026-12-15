//! RedundantAccessToObject: `ЭтотОбъект.Реквизит` inside the object itself, or `ОбщийМодуль.Метод()` /
//! `Справочники.Имя.Метод()` inside that very module.
use super::{module_type, ModuleType, Rule};
use crate::module::{kids, leaves};
use crate::{Diagnostic, Module};
use std::path::{Path, PathBuf};
use tree_sitter::Node;

pub static RULE: Rule = Rule { key: "RedundantAccessToObject", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const CHAIN_PARENT: &[&str] = &["access", "property_access", "call_expression"];

fn text(m: &Module, n: Node) -> String {
    let mut s = String::new();
    leaves(n, &mut |l| {
        if l.kind() != "line_comment" {
            s.push_str(m.src(l))
        }
    });
    s
}

fn is_this(s: &str) -> bool {
    crate::module::is_name(s, &["этотобъект", "thisobject"])
}

/// `ЭтотОбъект` followed by `.` (not by `[`).
fn this_dot(t: &str) -> bool {
    let i = t.find(['.', '[']).unwrap_or(t.len());
    is_this(&t[..i]) && t[i..].starts_with('.')
}

/// The object a common or manager module belongs to: (collection folder, name, its metadata file if any).
fn owner(path: &str) -> Option<(String, String, Option<PathBuf>)> {
    let p = Path::new(path);
    let mut dir = p.parent()?;
    if dir.file_name()? == "Ext" {
        dir = dir.parent()?;
    }
    let name = dir.file_name()?.to_str()?.to_string();
    let folder = dir.parent()?;
    let xml = folder.join(format!("{name}.xml"));
    let mdo = dir.join(format!("{name}.mdo"));
    let meta = [xml, mdo].into_iter().find(|f| f.exists());
    Some((folder.file_name()?.to_str()?.to_string(), name, meta))
}

fn cached(meta: &Path) -> bool {
    let t = std::fs::read_to_string(meta).unwrap_or_default();
    let low = t.to_lowercase();
    match low.find("returnvaluesreuse>") {
        Some(i) => !low[i + "returnvaluesreuse>".len()..].trim_start().starts_with("dontuse"),
        None => false,
    }
}

fn prefixes(folder: &str, name: &str) -> Vec<String> {
    let coll: &[&str] = match folder {
        "Catalogs" => &["Справочники", "Catalogs"],
        "Documents" => &["Документы", "Documents"],
        "AccountingRegisters" => &["РегистрыБухгалтерии", "AccountingRegisters"],
        "AccumulationRegisters" => &["РегистрыНакопления", "AccumulationRegisters"],
        "CalculationRegisters" => &["РегистрыРасчета", "CalculationRegisters"],
        "InformationRegisters" => &["РегистрыСведений", "InformationRegisters"],
        _ => &[],
    };
    if coll.is_empty() {
        vec![format!("{name}.")]
    } else {
        coll.iter().map(|c| format!("{c}.{name}.")).collect()
    }
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let t = module_type(&m.path);
    let (mut skip_lvalue, mut names) = (false, Vec::new());
    if matches!(t, ModuleType::Common | ModuleType::Manager) {
        if let Some((folder, name, Some(meta))) = owner(&m.path) {
            skip_lvalue = true;
            if !(t == ModuleType::Common && cached(&meta)) {
                names = prefixes(&folder, &name).into_iter().map(|p| p.to_lowercase()).collect();
            }
        }
    }
    let mut out = Vec::new();
    for n in m.of_kind(&["call_statement", "assignment_statement", "property_access", "access", "call_expression"]) {
        match n.kind() {
            "call_statement" => {
                let Some(c) = kids(n).into_iter().find(|k| k.is_named()) else { continue };
                if c.kind() == "method_call" {
                    continue;
                }
                let s = text(m, c);
                let low = s.to_lowercase();
                // A global call at the start (`Метод().А()`) is not checked.
                if low.split(['.', '[']).next().is_some_and(|b| b.contains('(')) {
                    continue;
                }
                if this_dot(&s) || names.iter().any(|p| low.starts_with(p.as_str()) && low.len() > p.len()) {
                    out.push(r.at(m, m.range(first_leaf(c)), ""));
                }
            }
            "assignment_statement" => {
                if skip_lvalue {
                    continue;
                }
                let Some(l) = n.child_by_field_name("left") else { continue };
                // The target ends with `.Свойство`, and `ЭтотОбъект` is followed by `.`.
                if l.kind() == "property_access" && this_dot(&text(m, l)) {
                    out.push(r.at(m, m.range(first_leaf(l)), ""));
                }
            }
            "property_access" | "access" | "call_expression" => {
                let parent = n.parent().map(|p| p.kind()).unwrap_or("");
                if CHAIN_PARENT.contains(&parent) || matches!(parent, "call_statement" | "assignment_statement" | "method_call") {
                    continue;
                }
                if this_dot(&text(m, n)) {
                    out.push(r.at(m, m.range(first_leaf(n)), ""));
                }
            }
            _ => {}
        }
    }
    for d in &mut out {
        d.message = "Избавьтесь от избыточного обращения внутри модуля через его имя или псевдоним ЭтотОбъект".into();
    }
    out
}

fn first_leaf(n: Node) -> Node {
    let mut x = n;
    while let Some(c) = x.child(0) {
        x = c;
    }
    x
}
