//! DuplicateRegion: two top-level regions with the same name (standard names in Russian and English count
//! as one).
use super::{empty_region::is_region, Rule};
use crate::module::kids;
use crate::{Diagnostic, Module};
use std::collections::BTreeMap;

pub static RULE: Rule = Rule { key: "DuplicateRegion", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const STANDARD: &[(&str, &str)] = &[
    ("ПрограммныйИнтерфейс", "Public"),
    ("СлужебныйПрограммныйИнтерфейс", "Internal"),
    ("СлужебныеПроцедурыИФункции", "Private"),
    ("ОбработчикиСобытий", "EventHandlers"),
    ("ОбработчикиСобытийФормы", "FormEventHandlers"),
    ("ОбработчикиСобытийЭлементовШапкиФормы", "FormHeaderItemsEventHandlers"),
    ("ОбработчикиКомандФормы", "FormCommandsEventHandlers"),
    ("ОписаниеПеременных", "Variables"),
    ("Инициализация", "Initialize"),
];

fn canon(name: &str) -> String {
    let l = name.to_lowercase();
    STANDARD
        .iter()
        .find(|(ru, en)| ru.to_lowercase() == l || en.to_lowercase() == l)
        .map_or(l, |(_, en)| en.to_lowercase())
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut groups: BTreeMap<String, Vec<tree_sitter::Node>> = BTreeMap::new();
    for n in kids(m.tree.root_node()) {
        if is_region(n) {
            if let Some(name) = n.child_by_field_name("name") {
                groups.entry(canon(m.src(name))).or_default().push(n);
            }
        }
    }
    let mut out: Vec<Diagnostic> = groups
        .into_values()
        .filter(|v| v.len() > 1)
        .map(|v| {
            let n = v[0];
            let name = n.child_by_field_name("name").unwrap();
            // From the `Область` keyword, without `#` (one byte).
            let start = m.pos_of_byte(n.start_byte() + 1);
            r.at(m, (start, m.pos(name.end_position())), format!("Нужно удалить дубли раздела \"{}\"", m.src(name)))
        })
        .collect();
    out.sort_by_key(|d| d.range);
    out
}
