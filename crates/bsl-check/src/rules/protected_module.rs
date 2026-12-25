//! ProtectedModule: the module's code is protected by a password — the dump has `//` and encrypted bytes
//! instead of the text, so nothing in it can be checked (and its methods are not known to other rules).
use super::Rule;
use crate::{Diagnostic, Module};

pub static RULE: Rule = Rule { key: "ProtectedModule", kind: "CODE_SMELL", severity: "MAJOR", default_on: true, check };

/// A module text that is a password-protected module: one `//` line of bytes that are not text.
pub fn is_protected(text: &str) -> bool {
    let t = text.trim_start_matches('\u{feff}');
    if !t.starts_with("//") {
        return false;
    }
    let head: String = t.chars().take(256).collect();
    let odd = head.chars().filter(|c| *c == '\u{fffd}' || (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))).count();
    odd * 4 > head.chars().count()
}

/// `Справочник.Имя`: the owner of a module file of a dump (`Kind/Name/Ext/…`, `Kind/Name/Forms/…`) or EDT.
fn owner(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let i = parts.iter().rposition(|p| KIND.iter().any(|k| k.0 == *p))?;
    let name = parts.get(i + 1)?;
    let kind = KIND.iter().find(|k| k.0 == parts[i])?.1;
    Some(format!("{kind}.{}", name.trim_end_matches(".bsl")))
}

pub(crate) const KIND: &[(&str, &str)] = &[
    ("CommonModules", "ОбщийМодуль"), ("Catalogs", "Справочник"), ("Documents", "Документ"), ("Enums", "Перечисление"),
    ("DataProcessors", "Обработка"), ("Reports", "Отчет"), ("InformationRegisters", "РегистрСведений"),
    ("AccumulationRegisters", "РегистрНакопления"), ("AccountingRegisters", "РегистрБухгалтерии"),
    ("CalculationRegisters", "РегистрРасчета"), ("ChartsOfCharacteristicTypes", "ПланВидовХарактеристик"),
    ("ChartsOfAccounts", "ПланСчетов"), ("ChartsOfCalculationTypes", "ПланВидовРасчета"), ("ExchangePlans", "ПланОбмена"),
    ("BusinessProcesses", "БизнесПроцесс"), ("Tasks", "Задача"), ("Constants", "Константа"), ("DocumentJournals", "ЖурналДокументов"),
    ("CommonForms", "ОбщаяФорма"), ("CommonCommands", "ОбщаяКоманда"), ("HTTPServices", "HTTPСервис"), ("WebServices", "WebСервис"),
    ("SettingsStorages", "ХранилищеНастроек"), ("FilterCriteria", "КритерийОтбора"), ("Sequences", "Последовательность"),
    ("ExternalDataSources", "ВнешнийИсточникДанных"), ("Configuration", "Конфигурация"),
];

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    if !is_protected(&m.text) {
        return vec![];
    }
    let who = owner(&m.path).unwrap_or_default();
    vec![r.at(m, ((0, 0), (0, 2)), format!("Исходный код модуля отсутствует из-за защиты паролем. {who}").trim_end().to_string())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected() {
        assert!(is_protected("\u{feff}//\u{fffd}=\u{fffd}o\\\u{fffd}q\u{fffd}\u{fffd}\u{fffd}\0\u{1}\u{fffd}\u{13}^_\u{1}"));
        assert!(!is_protected("// Обычный комментарий\nПроцедура А()\nКонецПроцедуры"));
        assert_eq!(owner("cfg/CommonModules/Защищенный/Ext/Module.bsl").as_deref(), Some("ОбщийМодуль.Защищенный"));
        assert_eq!(owner("cfg/Catalogs/Товары/Forms/ФормаЭлемента/Ext/Form/Module.bsl").as_deref(), Some("Справочник.Товары"));
    }
}
