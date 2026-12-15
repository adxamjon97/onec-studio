//! The strict typing (`//@strict-types`): each EDT-like check finds its error on a small module, and
//! the correct code next to it gives nothing.
use bsl_check::types::infer::{self, run};
use bsl_check::types::meta::Meta;
use bsl_check::Module;
use std::path::Path;

fn found(code: &str) -> Vec<(String, String)> {
    let cfg = Meta::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg"), false);
    let text = format!("//@strict-types\n\n{code}");
    let m = Module::parse("", &text);
    run(&m, Some(cfg)).into_iter().map(|f| (f.rule.to_string(), format!("{} | {}", &text[f.at.0..f.at.1], f.msg))).collect()
}

fn rules(code: &str) -> Vec<String> {
    found(code).into_iter().map(|f| f.0).collect()
}

const DOC: &str = "// Метод.\n//\n";

#[test]
fn literals_and_type_change() {
    let f = found(&format!("{DOC}Процедура П()\n\tА = 1;\n\tА = \"с\";\n\tБ = Новый Массив;\n\tБ = 2;\n\tВ = 1;\n\tВ = 2;\n\tГ = Неопределено;\n\tГ = 5;\nКонецПроцедуры\n"));
    assert_eq!(f.iter().filter(|x| x.0 == infer::STATEMENT_TYPE_CHANGE).count(), 2, "{f:#?}");
    assert!(f[0].1.contains("был «Число», стал «Строка»"), "{f:#?}");
}

#[test]
fn return_type_against_the_description() {
    let r = rules(&String::from("// Ф.\n//\n// Возвращаемое значение:\n//  Число - ч.\n//\nФункция Ф()\n\tВозврат \"строка\";\nКонецФункции\n\n// Г.\n//\n// Возвращаемое значение:\n//  Число, Неопределено - ч.\n//\nФункция Г()\n\tЕсли Истина Тогда\n\t\tВозврат 1;\n\tКонецЕсли;\n\tВозврат Неопределено;\nКонецФункции\n"));
    assert_eq!(r, [infer::FUNCTION_RETURN_VALUE_TYPE]);
}

#[test]
fn parameters_of_calls() {
    let doc = "// Ф.\n//\n// Параметры:\n//  Х - Число - х.\n//\n// Возвращаемое значение:\n//  Строка - с.\n//\nФункция Ф(Х)\n\tВозврат Строка(Х);\nКонецФункции\n\n";
    let f = found(&format!("{doc}{DOC}Процедура П()\n\tА = Ф(\"с\");\n\tБ = Ф(1, 2);\n\tВ = Ф(2);\n\tВ = ВРег(В);\n\tГ = Общий.Сумма(1, Истина);\nКонецПроцедуры\n"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::INVOCATION_PARAMETER_TYPE, infer::PARAMETER_COUNT, infer::INVOCATION_PARAMETER_TYPE], "{f:#?}");
    assert!(f[2].1.contains("Общий.Сумма"), "{f:#?}");
}

#[test]
fn methods_and_properties_of_known_types() {
    let f = found(&format!("{DOC}Процедура П()\n\tМ = Новый Массив;\n\tМ.Добавит(1);\n\tК = М.Количество() + 1;\n\tС = Новый Структура(\"А, Б\", 1, 2);\n\tХ = С.А;\n\tУ = С.В;\n\tЗ = Новый Запрос;\n\tР = З.Выполнить().Выгрузить();\n\tР.Свернуть(\"А\");\n\tТ = Р.Количество();\n\tЛ = З.Текстик;\nКонецПроцедуры\n"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::METHOD_NOT_FOUND, infer::PROPERTY_NOT_FOUND, infer::PROPERTY_NOT_FOUND], "{f:#?}");
    assert!(f[1].1.contains("ключи: А, Б"), "{f:#?}");
}

#[test]
fn configuration_types() {
    let f = found(&format!("{DOC}Процедура П()\n\tВ = Справочники.Валюты.НайтиПоКоду(\"1\");\n\tК = В.Курс;\n\tН = В.Наименование;\n\tЗ = В.Курсс;\n\tО = Справочники.Валюты.Основная();\n\tЮ = Справочники.Юани;\n\tВО = В.ПолучитьОбъект();\n\tВО.История.Добавить();\n\tВО.Записать();\n\tВО.Провести();\n\tВО.Курс = \"много\";\n\tВО.Курс = 2;\nКонецПроцедуры\n"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::PROPERTY_NOT_FOUND, infer::METADATA_OBJECT_NOT_FOUND, infer::METHOD_NOT_FOUND, infer::PROPERTY_VALUE_TYPE], "{f:#?}");
    assert!(f[0].1.contains("СправочникСсылка.Валюты"), "{f:#?}");
}

#[test]
fn collections_and_structures() {
    let doc_par = "// П.\n//\n// Параметры:\n//  С - Структура:\n//   * А - Число - а.\n//\nПроцедура ИзПараметра(С)\n\tС.Вставить(\"Б\", 1);\n\tС.Вставить(\"А\", \"с\");\nКонецПроцедуры\n\n";
    let f = found(&format!("{doc_par}{DOC}Процедура П()\n\tМ = Новый Массив;\n\tМ.Добавить(1);\n\tТ = Новый Массив; // Массив Из Строка\n\tТ.Добавить(\"с\");\n\tТ.Добавить(5);\n\tС = Новый Структура(\"А, Б\");\n\tС.Вставить(\"В\", 1);\n\tХ = С.В;\nКонецПроцедуры\n"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::STRUCTURE_KEY_MODIFICATION, infer::STRUCTURE_KEY_MODIFICATION, infer::TYPED_VALUE_TO_UNTYPED_COLLECTION, infer::INVOCATION_PARAMETER_TYPE, infer::STRUCTURE_CONSTRUCTOR_VALUE_TYPE], "{f:#?}");
}

#[test]
fn for_each_gives_the_element_type() {
    let r = rules(&format!("{DOC}Процедура П()\n\tЧасти = СтрРазделить(\"а,б\", \",\");\n\tДля Каждого Ч Из Части Цикл\n\t\tД = СтрДлина(Ч);\n\t\tЧ.Свойство();\n\tКонецЦикла;\nКонецПроцедуры\n"));
    assert_eq!(r, [infer::METHOD_NOT_FOUND]);
}

#[test]
fn undefined_before_a_check() {
    let code = format!("{DOC}Процедура П()\n\tМ = Новый Соответствие; // Соответствие Из Структура\n\tЗ = М.Получить(1);\n\tХ = З.Количество();\nКонецПроцедуры\n\n{DOC}Процедура Б()\n\tМ = Новый Соответствие; // Соответствие Из Структура\n\tЗ = М.Получить(1);\n\tЕсли З <> Неопределено Тогда\n\t\tХ = З.Количество();\n\tКонецЕсли;\nКонецПроцедуры\n");
    assert_eq!(rules(&code), [infer::UNDEFINED_ACCESS]);
}

#[test]
fn doc_comment_fields_and_constructors() {
    let f = found("// Ф.\n//\n// Возвращаемое значение:\n//  Структура:\n//   * А - Число - а.\n//   * Б -\n//\nФункция Ф()\n\tВозврат Новый Структура(\"А, В\", 1, 2);\nКонецФункции\n");
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::DOC_FIELD_TYPE, infer::CONSTRUCTOR_RETURN_SECTION], "{f:#?}");
    assert!(f[1].1.contains("«В»") && f[1].1.contains("«Б»"), "{f:#?}");
}

#[test]
fn unknown_types_give_nothing() {
    // forms, defined types, external values: nothing is guessed
    let r = rules(&String::from("// П.\n//\n// Параметры:\n//  Форма - ФормаКлиентскогоПриложения - ф.\n//  Х - ОпределяемыйТип.Организация - о.\n//\nПроцедура П(Форма, Х)\n\tФорма.Элементы.Поле.Видимость = Ложь;\n\tА = Х.Наименование;\n\tБ = ЛюбаяФункция().Что.Угодно();\n\tВ = Неизвестный.Метод(1, 2, 3);\n\tГ = А;\n\tГ = 1;\nКонецПроцедуры\n"));
    assert!(r.is_empty(), "{r:?}");
}

#[test]
fn not_strict_modules_are_not_checked() {
    let m = Module::parse("", "Процедура П()\n\tА = 1;\n\tА = \"с\";\nКонецПроцедуры\n");
    assert!(infer::analyze(&m).is_empty());
}

#[test]
fn branches_join_and_conditions_check() {
    // after Если the variable has the types of both branches; a branch that leaves does not count
    let code = format!("// Ф.\n//\n// Возвращаемое значение:\n//  Строка - с.\n//\nФункция Ф()\n\tЗ = Неопределено;\n\tПопытка\n\t\tЗ = Строка(1);\n\tИсключение\n\t\tЗ = Неопределено;\n\tКонецПопытки;\n\tВозврат ?(ТипЗнч(З) = Тип(\"Строка\"), З, \"\");\nКонецФункции\n\n{DOC}Процедура П()\n\tМ = Новый Соответствие; // Соответствие Из Структура\n\tЗ = М.Получить(1);\n\tЕсли З <> Неопределено И З.Количество() > 0 Тогда\n\tКонецЕсли;\n\tС = Новый Структура;\n\tЗначение = Неопределено;\n\tЕсли С.Свойство(\"А\", Значение) Тогда\n\t\tХ = Значение.Что;\n\tКонецЕсли;\n\tЕсли Истина Тогда\n\t\tА = 1;\n\tИначе\n\t\tА = \"с\";\n\tКонецЕсли;\n\tБ = СтрДлина(А);\nКонецПроцедуры\n");
    let r = rules(&code);
    assert!(r.is_empty(), "{:#?}", found(&code));
}

#[test]
fn a_returned_collection_is_typed_by_the_description() {
    let code = "// Ф.\n//\n// Возвращаемое значение:\n//  Массив Из Строка - с.\n//\nФункция Ф()\n\tР = Новый Массив;\n\tР.Добавить(\"а\");\n\tР.Добавить(1);\n\tВозврат Р;\nКонецФункции\n\n// Г.\n//\nПроцедура Г()\n\tР = Новый Массив;\n\tР.Добавить(\"а\");\n\tР.Добавить(\"б\");\nКонецПроцедуры\n";
    // a wrong element of the described array; the untyped one is told once
    assert_eq!(rules(code), [infer::INVOCATION_PARAMETER_TYPE, infer::TYPED_VALUE_TO_UNTYPED_COLLECTION]);
}

#[test]
fn maps_described_with_key_and_value() {
    let code = "// Ф.\n//\n// Возвращаемое значение:\n//  Соответствие Из КлючИЗначение:\n//   * Ключ - Строка\n//   * Значение - Массив Из Строка\n//\nФункция Ф()\n\tВозврат Новый Соответствие;\nКонецФункции\n\n// Г.\n//\nПроцедура Г()\n\tДля Каждого КЗ Из Ф() Цикл\n\t\tК = КЗ.Значение.Количество();\n\t\tН = КЗ.Значение.Нет();\n\tКонецЦикла;\nКонецПроцедуры\n";
    let f = found(code);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].1.contains("«Массив»"), "{f:#?}");
}

#[test]
fn platform_function_parameters() {
    let f = found(&format!("{DOC}Процедура П()\n\tА = СтрДлина(5);\n\tБ = НачалоДня(\"сегодня\");\n\tВ = СтрНайти(\"абв\", \"б\");\n\tГ = Лев(\"абв\", \"2\");\nКонецПроцедуры\n"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::INVOCATION_PARAMETER_TYPE; 3], "{f:#?}");
    assert!(f[0].1.contains("СтрДлина"), "{f:#?}");
}

#[test]
fn see_references_give_the_type() {
    // `см. НовыйРезультат` — the keys of the structure it builds are known
    let code = "// Р.\n//\n// Возвращаемое значение:\n//  Структура:\n//   * Успех - Булево - у.\n//\nФункция НовыйРезультат()\n\tВозврат Новый Структура(\"Успех\", Ложь);\nКонецФункции\n\n// П.\n//\n// Параметры:\n//  Результат - см. НовыйРезультат\n//\nПроцедура П(Результат)\n\tА = Результат.Успех;\n\tБ = Результат.Ошибка;\n\tВ = Общий.Сумма(1, 2).Нет;\nКонецПроцедуры\n";
    let f = found(code);
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::PROPERTY_NOT_FOUND, infer::PROPERTY_NOT_FOUND], "{f:#?}");
    assert!(f[1].1.contains("«Число»"), "{f:#?}");
}

#[test]
fn object_module_context_and_tabular_sections() {
    let cfg = Meta::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg"), false);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg/Catalogs/Валюты/Ext/ObjectModule.bsl");
    let text = format!("//@strict-types\n\n{DOC}Процедура П()\n\tК = Курс + 1;\n\tКурс = \"много\";\n\tЭтотОбъект.Пересчитать();\n\tЭтотОбъект.Удвоить();\n\tДля Каждого Стр Из История Цикл\n\t\tД = НачалоДня(Стр.Дата);\n\t\tН = Стр.НомерСтроки;\n\t\tХ = Стр.Время;\n\tКонецЦикла;\n\tНовая = История.Добавить();\n\tНовая.Дата = ТекущаяДата();\n\tЧ = История.Количество();\nКонецПроцедуры\n");
    let m = Module::parse(path.to_str().unwrap(), &text);
    let f: Vec<(String, String)> = run(&m, Some(cfg)).into_iter().map(|f| (f.rule.to_string(), f.msg)).collect();
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::PROPERTY_VALUE_TYPE, infer::METHOD_NOT_FOUND, infer::PROPERTY_NOT_FOUND], "{f:#?}");
}

#[test]
fn query_columns() {
    let code = format!("{DOC}Процедура П()\n\tЗапрос = Новый Запрос;\n\tЗапрос.Текст =\n\t\"ВЫБРАТЬ\n\t|\tВ.Ссылка КАК Валюта,\n\t|\tВ.Курс\n\t|ИЗ\n\t|\tСправочник.Валюты КАК В\";\n\tВыборка = Запрос.Выполнить().Выбрать();\n\tПока Выборка.Следующий() Цикл\n\t\tА = Выборка.Валюта;\n\t\tБ = Выборка.Курс;\n\t\tВ = Выборка.Код;\n\tКонецЦикла;\n\tТаблица = Запрос.Выполнить().Выгрузить();\n\tДля Каждого Стр Из Таблица Цикл\n\t\tГ = Стр.Наименование;\n\tКонецЦикла;\n\tЗапрос.Текст = ТекстЗапроса;\n\tВыборка = Запрос.Выполнить().Выбрать();\n\tД = Выборка.ЧтоУгодно;\nКонецПроцедуры\n");
    let f = found(&code);
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::PROPERTY_NOT_FOUND, infer::PROPERTY_NOT_FOUND], "{f:#?}");
    assert!(f[0].1.contains("колонки запроса: Валюта, Курс"), "{f:#?}");
}

#[test]
fn a_guard_call_on_the_same_values_checks_undefined() {
    let doc = "// М.\n//\n// Параметры:\n//  П - Число - п.\n//\n// Возвращаемое значение:\n//  Структура, Неопределено - м.\n//\nФункция М(П)\n\tВозврат Неопределено;\nКонецФункции\n\n// У.\n//\n// Параметры:\n//  П - Число - п.\n//\n// Возвращаемое значение:\n//  Булево - у.\n//\nФункция Умеет(П)\n\tВозврат Истина;\nКонецФункции\n\n";
    let code = format!("{doc}{DOC}Процедура А(Х)\n\tМодуль = М(Х);\n\tЕсли Умеет(Х) Тогда\n\t\tК = Модуль.Количество();\n\tКонецЕсли;\nКонецПроцедуры\n\n{DOC}Процедура Б(Х, Y)\n\tМодуль = М(Х);\n\tЕсли Умеет(Y) Тогда\n\t\tК = Модуль.Количество();\n\tКонецЕсли;\nКонецПроцедуры\n");
    assert_eq!(rules(&code), [infer::UNDEFINED_ACCESS]);
}

#[test]
fn keys_of_a_described_structure_keep_their_type() {
    let code = "// П.\n//\n// Параметры:\n//  Р - Структура:\n//   * Успех - Булево - у.\n//\nПроцедура П(Р)\n\tР.Успех = \"да\";\n\tР.Успех = Истина;\nКонецПроцедуры\n";
    assert_eq!(rules(code), [infer::PROPERTY_VALUE_TYPE]);
}

#[test]
fn added_columns_and_returned_results_of_other_functions() {
    let code = format!("// Ф.\n//\n// Возвращаемое значение:\n//  Структура:\n//   * А - Число - а.\n//\nФункция Ф()\n\tВозврат Г();\nКонецФункции\n\n// Г.\n//\n// Возвращаемое значение:\n//  Структура:\n//   * Б - Число - б.\n//\nФункция Г()\n\tР = Новый Структура(\"Б\", 1);\n\tВозврат Р;\nКонецФункции\n\n{DOC}Процедура П()\n\tЗапрос = Новый Запрос(\"ВЫБРАТЬ Т.А ИЗ Т\");\n\tТаблица = Запрос.Выполнить().Выгрузить();\n\tТаблица.Колонки.Добавить(\"Б\");\n\tДля Каждого С Из Таблица Цикл\n\t\tС.Б = 1;\n\tКонецЦикла;\nКонецПроцедуры\n");
    assert!(rules(&code).is_empty(), "{:#?}", found(&code));
}

#[test]
fn arguments_comments_skips_and_multiline_keys() {
    let doc = "// Ф.\n//\n// Параметры:\n//  А - Число - а.\n//  Б - Строка - б.\n//\nПроцедура Ф(А, Б = \"\")\nКонецПроцедуры\n\n";
    let code = format!("{doc}{DOC}Процедура П()\n\tФ(1, // первое\n\t\t\"с\");\n\tФ(, \"с\");\n\tС = Новый Структура(\"А,\n\t|Б\", 1, 2);\n\tХ = С.Б;\n\tЗаполнить(С);\n\tУ = С.В;\nКонецПроцедуры\n");
    assert!(rules(&code).is_empty(), "{:#?}", found(&code));
}
