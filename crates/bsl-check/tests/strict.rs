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

#[test]
fn english_names_of_platform_members_and_functions() {
    // the same code written in English: members and functions are found by either name
    let code = format!("{DOC}Procedure P()\n\tA = New Array;\n\tC = A.Count() + A.UBound();\n\tI = A.Find(1);\n\tQ = New Query;\n\tQ.Text = \"SELECT T.Ref AS Ref FROM Catalog.X AS T\";\n\tS = Q.Execute().Select();\n\tWhile S.Next() Do\n\t\tR = S.Ref;\n\t\tW = S.Wrong;\n\tEndDo;\n\tT = Q.Execute().Unload();\n\tT.GroupBy(\"Ref\");\n\tN = StrLen(5);\n\tD = BegOfDay(CurrentDate());\n\tB = A.Nope();\nEndProcedure\n");
    let f = found(&code);
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(r, [infer::PROPERTY_NOT_FOUND, infer::INVOCATION_PARAMETER_TYPE, infer::METHOD_NOT_FOUND], "{f:#?}");
    assert!(f[0].1.contains("колонки запроса: Ref"), "{f:#?}");
    assert!(f[1].1.contains("СтрДлина"), "{f:#?}");
}

#[test]
fn more_platform_types() {
    let code = format!("{DOC}Процедура П()\n\tФ = Новый Файл(\"x\");\n\tР = Ф.Размер() + 1;\n\tИ = Ф.ИмяБезРасширения + Ф.Расширение;\n\tЕсли Ф.Существует() И Ф.ЭтоФайл() Тогда\n\t\tФ.Удалить();\n\tКонецЕсли;\n\tТ = Новый ТекстовыйДокумент;\n\tТ.ДобавитьСтроку(\"а\");\n\tС = СтрДлина(Т.ПолучитьТекст()) + Т.КоличествоСтрок();\n\tЧ = Новый ЧтениеXML;\n\tЧ.УстановитьСтроку(\"<a/>\");\n\tПока Ч.Прочитать() Цикл\n\t\tИмя = Ч.ЛокальноеИмя;\n\t\tЗ = Ч.ЗначениеАтрибута(\"b\");\n\tКонецЦикла;\n\tЗапись = Новый ЗаписьXML;\n\tЗапись.УстановитьСтроку();\n\tЗапись.ЗаписатьНачалоЭлемента(\"a\");\n\tЗапись.ЗаписатьКонецЭлемента();\n\tХ = СтрДлина(Запись.Закрыть());\n\tСоединение = Новый HTTPСоединение(\"host\");\n\tОтвет = Соединение.ПолучитьЗаголовки(Новый HTTPЗапрос(\"/\"));\n\tК = Ответ.КодСостояния + 1;\n\tТело = Ответ.ПолучитьТелоКакДвоичныеДанные();\n\tРазмер = Тело.Размер();\n\tДля Каждого Найденный Из НайтиФайлы(\"/tmp\", \"*\") Цикл\n\t\tП = Найденный.ПолноеИмя;\n\t\tН = Найденный.Владелец;\n\tКонецЦикла;\n\tБ = ПолучитьДвоичныеДанныеИзBase64Строки(1);\n\tЗапрос = Новый Запрос(\"ВЫБРАТЬ 1 КАК А\");\n\tРезультат = Запрос.Выполнить();\n\tЕсли Не Результат.Пустой() Тогда\n\t\tВ = Результат.Выбрать();\n\tКонецЕсли;\nКонецПроцедуры\n");
    let f = found(&code);
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    // Файл has no Удалить, a found file has no Владелец, Base64 wants a string; the query result is not «may be Неопределено»
    assert_eq!(r, [infer::METHOD_NOT_FOUND, infer::PROPERTY_NOT_FOUND, infer::INVOCATION_PARAMETER_TYPE], "{f:#?}");
    assert!(f[0].1.contains("«Файл»") && f[1].1.contains("«Файл»"), "{f:#?}");
}

#[test]
fn form_module_attributes_and_items() {
    let cfg = Meta::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg"), false);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg/Catalogs/Валюты/Forms/ФормаЭлемента/Ext/Form/Module.bsl");
    let fill = "// З.\n//\n// Параметры:\n//  О - СправочникОбъект.Валюты - о.\n//\n&НаСервере\nПроцедура Заполнить(О)\nКонецПроцедуры\n\n";
    let text = format!("//@strict-types\n\n{fill}{DOC}&НаКлиенте\nПроцедура П()\n\tС = Сумма + 1;\n\tСумма = \"много\";\n\tОбъект.Курс = \"x\";\n\tК = Объект.Курс + 1;\n\tН = СтрДлина(Объект.Курс);\n\tДля Каждого Стр Из Объект.История Цикл\n\t\tД = НачалоДня(Стр.Дата);\n\t\tХ = Стр.Что;\n\tКонецЦикла;\n\tОбъект.История.Добавить().Дата = ТекущаяДата();\n\tОбъект.История.ВыгрузитьКолонку(\"Дата\");\n\tНовая = Объект.История.Добавить();\n\tДН = НачалоДня(Новая.Дата) + СтрДлина(Новая.НомерСтроки);\n\tЭлементы.Сумма.Видимость = Ложь;\n\tЛ = СтрДлина(Элементы.Сумма.Заголовок) + Элементы.Товары.ТекущаяСтрока;\n\tЭлементы.Сумма.ОбновитьТекстРедактирования();\n\tЭлементы.Новое.Видимость = Истина;\n\tТ = СтрДлина(ЭтаФорма.Сумма);\n\tЗаполнить(Объект);\n\tСтроки = Товары.НайтиСтроки(Новый Структура(\"Цена\", 1));\n\tЦ = Строки[0].Цена + Товары[0].Цена;\n\tЭтаФорма.Модифицированность = Истина;\nКонецПроцедуры\n\n{DOC}&НаСервереБезКонтекста\nПроцедура Б()\n\tСумма = \"строка\";\n\tОбъект = 1;\nКонецПроцедуры\n");
    let m = Module::parse(path.to_str().unwrap(), &text);
    let f: Vec<(String, String)> = run(&m, Some(cfg)).into_iter().map(|f| (f.rule.to_string(), format!("{} | {}", &text[f.at.0..f.at.1], f.msg))).collect();
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    // a typed attribute, a typed attribute of the main object, a number to СтрДлина three times (the row added to
    // a tabular section keeps its columns); the form data passed for the object, an unknown item, a member of form
    // data the table does not list (descriptions write ДанныеФормыКоллекция for rows too) are not reported
    assert_eq!(r, [infer::PROPERTY_VALUE_TYPE, infer::PROPERTY_VALUE_TYPE, infer::INVOCATION_PARAMETER_TYPE, infer::INVOCATION_PARAMETER_TYPE, infer::INVOCATION_PARAMETER_TYPE], "{f:#?}");
    assert!(f[3].1.contains("Новая.НомерСтроки"), "{f:#?}");
}

#[test]
fn query_column_types() {
    let text = "\"ВЫБРАТЬ\n\t|\tВ.Ссылка КАК Валюта,\n\t|\tВ.Курс,\n\t|\tВ.Наименование,\n\t|\tЕСТЬNULL(И.Дата, ДАТАВРЕМЯ(1, 1, 1)) КАК Дата,\n\t|\tКОЛИЧЕСТВО(И.НомерСтроки) КАК Записей,\n\t|\tТ.Что КАК Что\n\t|ИЗ\n\t|\tСправочник.Валюты КАК В\n\t|\tЛЕВОЕ СОЕДИНЕНИЕ Справочник.Валюты.История КАК И\n\t|\tПО И.Ссылка = В.Ссылка\n\t|\tЛЕВОЕ СОЕДИНЕНИЕ ВТ КАК Т\n\t|\tПО ИСТИНА\"";
    let code = format!("{DOC}Процедура П()\n\tЗапрос = Новый Запрос({text});\n\tВыборка = Запрос.Выполнить().Выбрать();\n\tПока Выборка.Следующий() Цикл\n\t\tД = СтрДлина(Выборка.Курс);\n\t\tН = СтрДлина(Выборка.Наименование);\n\t\tК = Выборка.Валюта.Курс + Выборка.Записей;\n\t\tХ = Выборка.Валюта.Нет;\n\t\tГ = Год(Выборка.Дата);\n\t\tЧ = СтрДлина(Выборка.Что) + Выборка.Что;\n\tКонецЦикла;\n\tДля Каждого Стр Из Запрос.Выполнить().Выгрузить() Цикл\n\t\tС = СтрДлина(Стр.Курс);\n\t\tС = СтрДлина(Стр.Наименование);\n\tКонецЦикла;\nКонецПроцедуры\n");
    let f = found(&code);
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    // a number to СтрДлина from the selection and from the table, a field the catalog does not have; the
    // name, the date with ЕСТЬNULL and a column of a temporary table are fine
    assert_eq!(r, [infer::INVOCATION_PARAMETER_TYPE, infer::PROPERTY_NOT_FOUND, infer::INVOCATION_PARAMETER_TYPE], "{f:#?}");
    assert!(f[1].1.contains("СправочникСсылка.Валюты"), "{f:#?}");
}

#[test]
fn form_properties_without_this_form() {
    let cfg = Meta::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg"), false);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/strict/cfg/Catalogs/Валюты/Forms/ФормаЭлемента/Ext/Form/Module.bsl");
    let text = format!("//@strict-types\n\n{DOC}&НаКлиенте\nПроцедура П()\n\tН = СтрДлина(Модифицированность);\n\tЗ = СтрДлина(Заголовок);\n\tЗаголовок = \"Новый\";\n\tТекущийЭлемент = Элементы.Сумма;\n\tТекущийЭлемент = Элементы.Товары;\n\tС = ЭтотОбъект.Сумма + 1;\n\tТ = СтрДлина(ЭтотОбъект.Сумма);\n\tП = СтрДлина(ПроверитьЗаполнение());\n\tХ = Параметры.Ключ;\n\tModified = Истина;\n\tЕсли Не ReadOnly Тогда\n\t\tW = СтрДлина(Width);\n\tКонецЕсли;\nКонецПроцедуры\n\n{DOC}&НаСервереБезКонтекста\nПроцедура Б()\n\tМодифицированность = 1;\n\tМодифицированность = \"с\";\nКонецПроцедуры\n");
    let m = Module::parse(path.to_str().unwrap(), &text);
    let f: Vec<(String, String)> = run(&m, Some(cfg)).into_iter().map(|f| (f.rule.to_string(), format!("{} | {}", &text[f.at.0..f.at.1], f.msg))).collect();
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    // Булево, Число (an attribute through ЭтотОбъект), Булево of a form method, Число (English) to СтрДлина;
    // assigning the form's properties makes no variables (ТекущийЭлемент changes its kind freely); without
    // the form context the name is a variable
    assert_eq!(r, [infer::INVOCATION_PARAMETER_TYPE, infer::INVOCATION_PARAMETER_TYPE, infer::INVOCATION_PARAMETER_TYPE, infer::INVOCATION_PARAMETER_TYPE, infer::STATEMENT_TYPE_CHANGE], "{f:#?}");
    assert!(f[0].1.contains("Булево") && f[3].1.contains("Width"), "{f:#?}");
}

#[test]
fn query_text_from_variables_temporary_tables_and_union() {
    let methods = "// Д.\n//\n// Параметры:\n//  Т - Строка - т.\n//\nПроцедура Дополнить(Т)\nКонецПроцедуры\n\n// И.\n//\n// Параметры:\n//  З - Запрос - з.\n//\nПроцедура Изменить(З)\nКонецПроцедуры\n\n";
    // a batch built in steps: a temporary table, then a union with it
    let a = "Процедура А()\n\tТекст = \"ВЫБРАТЬ В.Ссылка КАК Валюта, В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;\";\n\tТекст = Текст + Символы.ПС + \"ВЫБРАТЬ ВТ.Курс КАК Курс, ВТ.Валюта КАК Валюта ИЗ ВТ КАК ВТ\n\t|ОБЪЕДИНИТЬ ВСЕ\n\t|ВЫБРАТЬ \"\"\"\", ЗНАЧЕНИЕ(Справочник.Валюты.Рубль) ИЗ Справочник.Валюты КАК В\";\n\tЗапрос = Новый Запрос(Текст);\n\tВыборка = Запрос.Выполнить().Выбрать();\n\tПока Выборка.Следующий() Цикл\n\t\tК = СтрДлина(Выборка.Курс);\n\t\tД = СтрДлина(Выборка.Валюта);\n\t\tН = Выборка.Нет;\n\tКонецЦикла;\nКонецПроцедуры\n\n";
    // the text changed on one way of a branch, passed to a method, changed in a loop, made by a function:
    // its columns are not known; a platform function does not change it
    let b = "Процедура Б()\n\tТекст = \"ВЫБРАТЬ В.Курс КАК Курс ПОМЕСТИТЬ ВТ ИЗ Справочник.Валюты КАК В;\n\t|ВЫБРАТЬ ВТ.Курс ИЗ ВТ КАК ВТ\";\n\tЗапрос = Новый Запрос;\n\tЗапрос.Текст = Текст;\n\tД = СтрДлина(Запрос.Выполнить().Выбрать().Курс);\n\tТ2 = \"ВЫБРАТЬ 1 КАК А\";\n\tЕсли Д > 0 Тогда\n\t\tТ2 = Т2 + \", 2 КАК Б\";\n\tКонецЕсли;\n\tЗапрос.Текст = Т2;\n\tХ2 = Запрос.Выполнить().Выбрать().Б;\n\tТ3 = \"ВЫБРАТЬ 1 КАК А\";\n\tДополнить(Т3);\n\tЗапрос.Текст = Т3;\n\tХ3 = Запрос.Выполнить().Выбрать().Б;\n\tТ4 = \"ВЫБРАТЬ 1 КАК А\";\n\tДля Сч = 1 По 2 Цикл\n\t\tЗапрос.Текст = Т4;\n\t\tХ4 = Запрос.Выполнить().Выбрать().Б;\n\t\tТ4 = Т4 + \", 2 КАК Б\";\n\tКонецЦикла;\n\tТ5 = СтрЗаменить(\"ВЫБРАТЬ 1 КАК А\", \"А\", \"Б\");\n\tЗапрос.Текст = Т5;\n\tХ5 = Запрос.Выполнить().Выбрать().Б;\n\tЗапрос.Текст = \"ВЫБРАТЬ 1 КАК А\";\n\tИзменить(Запрос);\n\tХ6 = Запрос.Выполнить().Выбрать().Б;\n\tТ7 = \"ВЫБРАТЬ 1 КАК А\";\n\tДлина = СтрДлина(Т7);\n\tЗапрос.Текст = Т7;\n\tХ7 = Запрос.Выполнить().Выбрать().Б;\nКонецПроцедуры\n";
    let f = found(&format!("{methods}{DOC}{a}{DOC}{b}"));
    let r: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    // А: a reference to СтрДлина (Число, Строка of the union fits), a column the query does not have;
    // Б: a number from the temporary table to СтрДлина, a column of the text kept through СтрДлина
    assert_eq!(r, [infer::INVOCATION_PARAMETER_TYPE, infer::PROPERTY_NOT_FOUND, infer::INVOCATION_PARAMETER_TYPE, infer::PROPERTY_NOT_FOUND], "{f:#?}");
    assert!(f[0].1.contains("Выборка.Валюта") && f[1].1.contains("колонки запроса: Валюта, Курс"), "{f:#?}");
}

#[test]
fn a_parameter_the_method_assigns_gives_the_variable_a_new_value() {
    let fill = "// З.\n//\n// Параметры:\n//  А - Произвольный - а.\n//  Б - Произвольный - б.\n//\nПроцедура Заполнить(Знач А, Б)\n\tБ = Строка(А);\n\tА = 1;\nКонецПроцедуры\n\n";
    let code = format!("{fill}{DOC}Процедура П()\n\tАдрес = Новый УникальныйИдентификатор;\n\tЗаполнить(1, Адрес);\n\tД = СтрДлина(Адрес);\n\tИд = Новый УникальныйИдентификатор;\n\tЗаполнить(Ид, 2);\n\tД2 = СтрДлина(Ид);\nКонецПроцедуры\n");
    let f = found(&code);
    // `Б` is assigned in the method: `Адрес` is not known after the call; `А` is `Знач`: `Ид` keeps its type
    assert_eq!(f.len(), 1, "{f:#?}");
    assert!(f[0].0 == infer::INVOCATION_PARAMETER_TYPE && f[0].1.starts_with("Ид |"), "{f:#?}");
}
