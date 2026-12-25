//! AssignToReadOnlyProperty: a value is assigned to a property the platform gives only for reading
//! (`Объект.Ссылка = ...`, `Запрос.Параметры = ...`), where the type of the value is known.
//! The read-only properties come from the platform help: data/platform/readonly.tsv.
use super::Rule;
use crate::types::infer::member_uses;
use crate::{Diagnostic, Module};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub static RULE: Rule = Rule { key: "AssignToReadOnlyProperty", kind: "ERROR", severity: "MAJOR", default_on: true, check };

/// lower owner → lower property names (Russian and English).
fn table() -> &'static HashMap<String, HashSet<String>> {
    static T: OnceLock<HashMap<String, HashSet<String>>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m: HashMap<String, HashSet<String>> = HashMap::new();
        for l in include_str!("../../data/platform/readonly.tsv").lines().filter(|l| !l.starts_with('#')) {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() == 3 {
                let e = m.entry(c[0].to_lowercase()).or_default();
                e.insert(c[1].to_lowercase());
                e.insert(c[2].to_lowercase());
            }
        }
        m
    })
}

/// Is the property read only for this type (`СправочникОбъект.Товары` is looked up as `СправочникОбъект`)?
fn read_only(owner: &str, prop: &str) -> bool {
    let o = owner.to_lowercase();
    let generic = o.split('.').next().unwrap_or("");
    let p = prop.to_lowercase();
    [o.as_str(), generic].iter().any(|k| table().get(*k).is_some_and(|s| s.contains(&p)))
}

/// The base of `База.Свойство` is a variable that takes its value from a function of the configuration: its
/// type then comes from a description (`см. ...`) that may mean something else, so it is not trusted here.
fn from_call(m: &Module, prop: tree_sitter::Node) -> bool {
    let Some(access) = crate::module::ancestors(prop).find(|x| x.kind() == "property_access") else { return false };
    let mut base = match access.named_child(0) {
        Some(b) => b,
        None => return false,
    };
    while base.kind() == "access" && base.named_child_count() == 1 {
        base = base.named_child(0).unwrap();
    }
    if base.kind() != "identifier" {
        return false;
    }
    let Some(f) = m.method_of(base) else { return false };
    crate::module::var_refs(m, f.0, m.src(base))
        .into_iter()
        .filter(|r| crate::module::is_definition(*r))
        .any(|d| d.parent().and_then(|a| a.child_by_field_name("right")).is_some_and(|r| {
            let mut stack = vec![r];
            while let Some(x) = stack.pop() {
                if matches!(x.kind(), "method_call" | "call_expression") {
                    return true;
                }
                if x.kind() == "new_expression" {
                    continue;
                }
                stack.extend(crate::module::kids(x));
            }
            false
        }))
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let root = m.tree.root_node();
    for (a, z, owners, name) in member_uses(m) {
        if owners.is_empty() || !owners.iter().all(|o| read_only(o, &name)) {
            continue;
        }
        // the property is the last part of the left side of an assignment
        let Some(n) = root.descendant_for_byte_range(a, z) else { continue };
        let assigned = crate::module::ancestors(n).find(|x| x.kind() == "assignment_statement").and_then(|s| s.child_by_field_name("left")).is_some_and(|l| l.end_byte() == z && l.start_byte() <= a);
        if assigned && !from_call(m, n) {
            out.push(r.at(m, (m.pos_of_byte(a), m.pos_of_byte(z)), format!("Свойство \"{name}\" доступно только для чтения; присвоение значения не допускается")));
        }
    }
    out.sort_by_key(|d| d.range);
    out.dedup_by_key(|d| d.range);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_properties() {
        assert!(read_only("СправочникОбъект.Товары", "Ссылка"));
        assert!(read_only("Запрос", "Parameters"));
        assert!(!read_only("Запрос", "Текст"));
        assert!(!read_only("РасширениеКонфигурации", "ЗащитаОтОпасныхДействий"));
        // the type of a value from a function of the configuration is not trusted
        let m = Module::parse("a.bsl", "Процедура Б()\n\tП = ОбщийМодуль.Параметры();\n\tП.Параметры = 1;\nКонецПроцедуры\n");
        assert!(check(&m, &RULE).is_empty());
        let text = "Процедура А()\n\tЗ = Новый Запрос;\n\tЗ.Параметры = Новый Структура;\n\tЗ.Текст = \"\";\n\tП = З.Параметры;\nКонецПроцедуры\n";
        let m = Module::parse("a.bsl", text);
        let got: Vec<_> = check(&m, &RULE).into_iter().map(|d| (d.range, d.message)).collect();
        assert_eq!(got, vec![(((2, 3), (2, 12)), "Свойство \"Параметры\" доступно только для чтения; присвоение значения не допускается".to_string())]);
    }
}
