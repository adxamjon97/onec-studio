//! ServerMethodWithoutContext (1C:Code style V8, ITS «клиент-серверное взаимодействие»): a `&НаСервере` method
//! of a managed form that uses nothing of the form — no form attributes, Элементы, Параметры, ЭтаФорма, module
//! variables, no other methods with the form context. As `&НаСервереБезКонтекста` the form's data would not go
//! to the server with every call. Only methods called from the client (`&НаКлиенте`) are suggested: a call from
//! another server method sends nothing. Form and element event handlers are not suggested (the platform calls them).
use super::{module_type, ModuleType, Rule};
use crate::module::{is_name, Method};
use crate::{Diagnostic, Module};
use std::collections::HashSet;

pub static RULE: Rule = Rule { key: "ServerMethodWithoutContext", kind: "CODE_SMELL", severity: "INFO", default_on: true, check };

const SERVER: &[&str] = &["НаСервере", "AtServer"];
const NO_CONTEXT: &[&str] = &["НаСервереБезКонтекста", "AtServerNoContext", "НаКлиентеНаСервереБезКонтекста", "AtClientAtServerNoContext"];
/// Words that are the form's own data or properties.
const FORM: &[&str] = &[
    "Элементы", "Items", "ЭтаФорма", "ThisForm", "ЭтотОбъект", "ThisObject", "Параметры", "Parameters",
    "Модифицированность", "Modified", "ТолькоПросмотр", "ReadOnly", "Заголовок", "Title", "КлючУникальности",
    "UniqueKey", "Команды", "Commands", "РеквизитФормыВЗначение", "FormAttributeToValue", "ЗначениеВРеквизитФормы",
    "ValueToFormAttribute", "ВладелецФормы", "FormOwner", "РежимОткрытияОкна", "WindowOpeningMode",
    "ИзменитьРеквизиты", "ChangeAttributes", "ПолучитьРеквизиты", "GetAttributes", "Объект", "Object",
    "Запись", "Record", "Список", "List", "ПутьКлючевойОперации", "КлючНазначенияИспользования",
    "УникальныйИдентификатор", "UUID", "ТекущийЭлемент", "CurrentItem", "Окно", "Window", "ИмяФормы", "FormName",
    "РежимВыбора", "ChoiceMode", "ЗакрыватьПриВыборе", "CloseOnChoice", "АвтоЗаголовок", "AutoTitle",
    "ЗакрыватьПриЗакрытииВладельца", "CloseOnOwnerClose", "КлючСохраненияПоложенияОкна", "WindowOptionsKey",
    "КлючНазначенияФормы", "PurposeUseKey", "ПоложениеКоманднойПанели", "CommandBarLocation", "Открыта", "IsOpen",
    // methods of the form itself
    "Закрыть", "Close", "Открыть", "Open", "Записать", "Write", "Прочитать", "Read", "ОповеститьОВыборе",
    "NotifyChoice", "Активизировать", "Activate", "ОбновитьОтображениеДанных", "RefreshDataRepresentation",
    "ПроверитьЗаполнение", "CheckFilling", "ПодключитьОбработчикОжидания", "AttachIdleHandler",
    "ОтключитьОбработчикОжидания", "DetachIdleHandler", "ПолучитьФорму", "ОтобразитьИзменениеДанных",
];

fn directive(m: &Module, f: &Method) -> Option<String> {
    f.annotations().iter().map(|a| m.src(*a).trim_start_matches('&').trim().to_string()).find(|a| is_name(a, SERVER) || is_name(a, NO_CONTEXT) || is_name(a, &["НаКлиенте", "AtClient"]))
}

/// The bare names a method's body uses (not `.Имя` after a dot), lowercase.
fn names(m: &Module, f: &Method) -> HashSet<String> {
    let mut out = HashSet::new();
    for id in m.identifiers_in(f.0.start_byte(), f.0.end_byte()) {
        let before = m.text[..id.start_byte()].trim_end();
        if before.ends_with('.') || before.ends_with('&') {
            continue;
        }
        out.insert(m.src(id).to_lowercase());
    }
    out
}

fn check(m: &Module, r: &Rule) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if module_type(&m.path) != ModuleType::Form || super::ordinary_form(&m.path) {
        return out;
    }
    let attrs = crate::config::form_attributes(&m.path);
    // the form's file: its event and element handlers are named there
    let p = std::path::Path::new(&m.path);
    let form_text = p.parent().and_then(|d| [d.join("Form.form"), d.with_extension("xml")].into_iter().find(|f| f.is_file())).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let methods = m.methods();
    // methods with the form context: &НаСервере, &НаКлиенте, or none (a form module's default)
    let with_context: HashSet<String> = methods.iter().filter(|f| !directive(m, f).is_some_and(|d| is_name(&d, NO_CONTEXT))).map(|f| m.src(f.name()).to_lowercase()).collect();
    let module_vars: HashSet<String> = m
        .of_kind(&["var_definition"])
        .into_iter()
        .filter(|d| m.method_of(*d).is_none())
        .flat_map(|d| crate::module::kids(d).into_iter().filter(|k| k.kind() == "variable_spec").filter_map(|v| v.child_by_field_name("name")).map(|n| m.src(n).to_lowercase()).collect::<Vec<_>>())
        .collect();
    let form_words: HashSet<String> = FORM.iter().map(|w| w.to_lowercase()).collect();
    // names called from the client (`&НаКлиенте` methods): only such a call sends the form to the server
    let called_from_client: HashSet<String> = methods
        .iter()
        .filter(|f| directive(m, f).is_some_and(|d| is_name(&d, &["НаКлиенте", "AtClient"])))
        .flat_map(|f| names(m, f))
        .collect();
    for f in &methods {
        if !directive(m, f).is_some_and(|d| is_name(&d, SERVER)) {
            continue;
        }
        let name = m.src(f.name());
        if form_text.contains(&format!(">{name}<")) || form_text.contains(&format!("\"{name}\"")) {
            continue;
        }
        let own = name.to_lowercase();
        if !called_from_client.contains(&own) {
            continue;
        }
        let used = names(m, f);
        let params: HashSet<String> = f.params().iter().filter_map(|p| p.child_by_field_name("name")).map(|n| m.src(n).to_lowercase()).collect();
        let context = used.iter().filter(|u| !params.contains(*u)).any(|u| {
            attrs.contains(u) || form_words.contains(u) || module_vars.contains(u) || (u != &own && with_context.contains(u))
        });
        if !context {
            out.push(r.node(m, f.name(), format!("Метод \"{name}\" не использует данные формы: объявите его &НаСервереБезКонтекста, чтобы при вызове на сервер не передавались данные формы")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_methods() {
        let d = std::env::temp_dir().join(format!("smwc-{}", std::process::id()));
        let form = d.join("Catalogs/Т/Forms/Ф/Ext/Form");
        std::fs::create_dir_all(&form).unwrap();
        std::fs::write(d.join("Catalogs/Т/Forms/Ф/Ext/Form.xml"), "<Form><Events><Event name=\"OnCreateAtServer\">ПриСозданииНаСервере</Event></Events><Attributes><Attribute name=\"Курс\" id=\"1\"/></Attributes></Form>").unwrap();
        let text = "Перем Кэш;\n\n&НаКлиенте\nПроцедура Команда(К)\n\tСумма(1, 2);\n\tЗаполнитьКурс();\n\tСКэшем();\n\tЧерезДругой();\n\tСвойство(1);\nКонецПроцедуры\n\n&НаСервере\nПроцедура ПриСозданииНаСервере(Отказ, СтандартнаяОбработка)\nКонецПроцедуры\n\n&НаСервере\nФункция Сумма(А, Б)\n\tВозврат А + Б;\nКонецФункции\n\n&НаСервере\nПроцедура ЗаполнитьКурс()\n\tКурс = 1;\nКонецПроцедуры\n\n&НаСервере\nПроцедура СКэшем()\n\tКэш = 1;\nКонецПроцедуры\n\n&НаСервере\nПроцедура ЧерезДругой()\n\tЗаполнитьКурс();\nКонецПроцедуры\n\n&НаСервере\nФункция Свойство(С)\n\tВозврат С.Параметры;\nКонецФункции\n";
        let path = form.join("Module.bsl");
        let m = Module::parse(path.to_string_lossy().to_string(), text);
        let got: Vec<String> = check(&m, &RULE).into_iter().map(|d| d.message.split('"').nth(1).unwrap().to_string()).collect();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(got, vec!["Сумма", "Свойство"]);
    }
}
