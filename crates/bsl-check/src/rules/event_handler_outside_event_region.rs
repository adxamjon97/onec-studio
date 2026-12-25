//! EventHandlerOutsideEventRegion: a method that handles a platform event of the module's object
//! (`ПередЗаписью` in an object module, `ОбработкаКоманды`, `ПриНачалеРаботыСистемы`, ...) lies outside the
//! standard region «ОбработчикиСобытий». The events are taken from the platform help: data/platform/events.tsv.
use super::empty_region::is_region;
use super::{module_type, ModuleType, Rule};
use crate::module::ancestors;
use crate::{Diagnostic, Module};
use std::collections::HashMap;
use std::sync::OnceLock;


/// The parameters an event handler may have: (required, all) for each variant of the syntax.
pub type Signatures = Vec<(usize, usize)>;

/// Events whose handler may still have the parameters of an older platform: (event, count).
const LEGACY: &[(&str, usize)] = &[
    // ОбработкаЗаполнения(ДанныеЗаполнения, СтандартнаяОбработка), before ТекстЗаполнения (8.2)
    ("ОбработкаЗаполнения", 2),
    // ПередНачаломРаботыСистемы() before Отказ
    ("ПередНачаломРаботыСистемы", 0),
];

/// owner → event name (Russian and English, lowercase) → signatures.
fn events() -> &'static HashMap<String, HashMap<String, Signatures>> {
    static E: OnceLock<HashMap<String, HashMap<String, Signatures>>> = OnceLock::new();
    E.get_or_init(|| {
        let mut m: HashMap<String, HashMap<String, Signatures>> = HashMap::new();
        for l in include_str!("../../data/platform/events.tsv").lines().filter(|l| !l.starts_with('#')) {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() >= 3 {
                let sigs: Signatures = c
                    .get(3)
                    .unwrap_or(&"")
                    .split(';')
                    .filter_map(|v| v.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
                    .collect();
                let mut sigs = sigs;
                // older forms the platform still accepts (a parameter added later)
                if let Some((_, n)) = LEGACY.iter().find(|(e, _)| *e == c[1]) {
                    sigs.push((*n, *n));
                }
                let e = m.entry(c[0].to_string()).or_default();
                e.insert(c[1].to_lowercase(), sigs.clone());
                e.insert(c[2].to_lowercase(), sigs);
            }
        }
        m
    })
}

/// The object kind of a module file (`Справочник` for `Catalogs/Товары/Ext/ObjectModule.bsl`).
fn kind_of(path: &str) -> Option<&'static str> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let i = parts.iter().rposition(|p| super::protected_module::KIND.iter().any(|k| k.0 == *p))?;
    super::protected_module::KIND.iter().find(|k| k.0 == parts[i]).map(|k| k.1)
}

/// Is `name` an event the module handles?
pub fn is_event(path: &str, name: &str) -> bool {
    event(path, name).is_some()
}

/// The signatures of the event `name` of the module, when it is one.
pub fn event(path: &str, name: &str) -> Option<&'static Signatures> {
    let l = name.to_lowercase();
    let of = |owner: &str| events().get(owner).and_then(|e| e.get(&l));
    let global = |only: Option<&[&str]>| of("Глобальный контекст").filter(|_| only.is_none_or(|o| o.iter().any(|x| x.to_lowercase() == l)));
    match module_type(path) {
        ModuleType::Object => of(&format!("{}Объект", kind_of(path)?)),
        ModuleType::Manager => of(&format!("{}Менеджер", kind_of(path)?)),
        ModuleType::RecordSet => of(&format!("{}НаборЗаписей", kind_of(path)?)),
        ModuleType::ValueManager => of("КонстантаМенеджерЗначения"),
        ModuleType::Command => of("Модуль команды"),
        ModuleType::Session => global(Some(&["УстановкаПараметровСеанса", "SessionParametersSetting"])),
        ModuleType::ExternalConnection => global(Some(&["ПриНачалеРаботыСистемы", "OnStart", "ПриЗавершенииРаботыСистемы", "OnExit"])),
        ModuleType::ManagedApplication | ModuleType::OrdinaryApplication => {
            global(None).filter(|_| !matches!(l.as_str(), "установкапараметровсеанса" | "sessionparameterssetting"))
        }
        _ => None,
    }
}

pub mod outside_region {
    use super::*;
    pub static RULE: Rule = Rule { key: "EventHandlerOutsideEventRegion", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for f in m.methods() {
            let name = m.src(f.name());
            if !is_event(&m.path, name) {
                continue;
            }
            let region = ancestors(f.0).find(|a| is_region(*a)).and_then(|reg| reg.child_by_field_name("name")).map(|n| m.src(n).to_lowercase());
            if !matches!(region.as_deref(), Some("обработчикисобытий" | "eventhandlers")) {
                out.push(r.node(m, f.name(), format!("Метод \"{name}\" — обработчик платформенного события и должен находиться в стандартной области «Обработчики событий»")));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_of_modules() {
        assert!(is_event("cfg/Catalogs/Т/Ext/ObjectModule.bsl", "ПередЗаписью"));
        assert!(is_event("cfg/Documents/Д/Ext/ObjectModule.bsl", "ОбработкаПроведения"));
        assert!(!is_event("cfg/Catalogs/Т/Ext/ObjectModule.bsl", "ОбработкаПроведения"));
        assert!(is_event("cfg/InformationRegisters/Р/Ext/RecordSetModule.bsl", "BeforeWrite"));
        assert!(is_event("cfg/Catalogs/Т/Ext/ManagerModule.bsl", "ОбработкаПолученияДанныхВыбора"));
        assert!(is_event("cfg/Ext/SessionModule.bsl", "УстановкаПараметровСеанса"));
        assert!(!is_event("cfg/Ext/ManagedApplicationModule.bsl", "УстановкаПараметровСеанса"));
        assert!(is_event("cfg/Ext/ManagedApplicationModule.bsl", "ПриНачалеРаботыСистемы"));
        assert!(!is_event("cfg/CommonModules/М/Ext/Module.bsl", "ПередЗаписью"));
    }
}

/// EventHandlerInvalidSignature: a handler of a platform event has another number of parameters than the event.
pub mod invalid_signature {
    use super::*;
    pub static RULE: Rule = Rule { key: "EventHandlerInvalidSignature", kind: "ERROR", severity: "MAJOR", default_on: true, check };

    fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for f in m.methods() {
            let name = m.src(f.name());
            let Some(sigs) = event(&m.path, name).filter(|s| !s.is_empty()) else { continue };
            let n = f.params().len();
            if sigs.iter().any(|(min, max)| n >= *min && n <= *max) {
                continue;
            }
            let expected = sigs.iter().map(|s| s.1).max().unwrap_or(0);
            out.push(r.node(m, f.name(), format!("Сигнатура обработчика \"{name}\" не совпадает с контрактом события платформы: ожидается до {expected} параметров, объявлено {n}")));
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn counts() {
            let text = "Процедура ОбработкаПроведения(Отказ)\nКонецПроцедуры\nПроцедура ПередЗаписью(Отказ, РежимЗаписи, РежимПроведения)\nКонецПроцедуры\n";
            let m = Module::parse("cfg/Documents/Д/Ext/ObjectModule.bsl", text);
            let got: Vec<String> = check(&m, &RULE).into_iter().map(|d| d.message).collect();
            assert_eq!(got, vec!["Сигнатура обработчика \"ОбработкаПроведения\" не совпадает с контрактом события платформы: ожидается до 2 параметров, объявлено 1"]);
        }
    }
}
