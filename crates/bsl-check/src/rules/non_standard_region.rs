//! NonStandardRegion: a top-level region whose name is not among the standard ones for the module kind.
use super::empty_region::is_region;
use super::{module_type, ModuleType, Rule};
use crate::module::{ancestors, is_name};
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "NonStandardRegion", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const PUBLIC: &[&str] = &["ПрограммныйИнтерфейс", "Public"];
const INTERNAL: &[&str] = &["СлужебныйПрограммныйИнтерфейс", "Internal"];
const PRIVATE: &[&str] = &["СлужебныеПроцедурыИФункции", "Private"];
const EVENTS: &[&str] = &["ОбработчикиСобытий", "EventHandlers"];
const VARIABLES: &[&str] = &["ОписаниеПеременных", "Variables"];
const INIT: &[&str] = &["Инициализация", "Initialize"];
const FORM_EVENTS: &[&str] = &["ОбработчикиСобытийФормы", "FormEventHandlers"];
const FORM_HEADER: &[&str] = &["ОбработчикиСобытийЭлементовШапкиФормы", "FormHeaderItemsEventHandlers"];
const FORM_COMMANDS: &[&str] = &["ОбработчикиКомандФормы", "FormCommandsEventHandlers"];
/// Prefix: `ОбработчикиСобытийЭлементовТаблицыФормыТовары`.
const FORM_TABLE: &[&str] = &["ОбработчикиСобытийЭлементовТаблицыФормы", "FormTableItemsEventHandlers"];

fn standard(t: ModuleType) -> Option<Vec<&'static [&'static str]>> {
    use ModuleType::*;
    let v: Vec<&[&str]> = match t {
        Form => vec![VARIABLES, FORM_EVENTS, FORM_HEADER, FORM_COMMANDS, INIT],
        Object | RecordSet => vec![VARIABLES, PUBLIC, EVENTS, INTERNAL, INIT],
        ValueManager => vec![VARIABLES, PUBLIC, EVENTS, INTERNAL],
        Common => vec![PUBLIC, INTERNAL],
        ManagedApplication | OrdinaryApplication => vec![VARIABLES, PUBLIC, EVENTS],
        Command | Session | HttpService | WebService => vec![EVENTS],
        ExternalConnection => vec![PUBLIC, EVENTS],
        Manager => vec![PUBLIC, EVENTS, INTERNAL, INIT],
        Unknown => return None,
    };
    Some(v)
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let t = module_type(&m.path);
    let Some(names) = standard(t) else { return vec![] };
    let top: Vec<_> = m.of_kind(&["preprocessor"]).into_iter().filter(|p| is_region(*p) && !ancestors(*p).any(is_region)).collect();
    let mut out = Vec::new();
    for reg in top {
        let Some(n) = reg.child_by_field_name("name") else { continue };
        let name = m.src(n);
        let lower = name.to_lowercase();
        let ok = is_name(name, PRIVATE)
            || names.iter().any(|ns| is_name(name, ns))
            || (t == ModuleType::Form && FORM_TABLE.iter().any(|p| lower.starts_with(&p.to_lowercase())));
        if !ok {
            // from the word `Область` (BSL LS does not count the `#`)
            let kw = reg.child(0).unwrap();
            let skip = m.src(kw).len() - m.src(kw).trim_start_matches(['#', ' ', '\t']).len();
            let start = m.pos_of_byte(kw.start_byte() + skip);
            out.push(r.at(m, (start, m.range(n).1), format!("Нужно удалить нестандартный раздел \"{name}\"")));
        }
    }
    out
}
