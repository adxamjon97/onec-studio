//! CompositeFieldDereference on a small configuration (tests/meta-composite): a register written by two
//! documents, a catalog with an attribute of two document types.
use bsl_check::Module;

fn found(text: &str) -> Vec<String> {
    let path = format!("{}/tests/meta-composite/CommonModules/М/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR"));
    let m = Module::parse(path, text);
    bsl_check::check(&m, &["CompositeFieldDereference".to_string()]).into_iter().filter(|d| d.code == "CompositeFieldDereference").map(|d| d.message).collect()
}

#[test]
fn composite_fields() {
    let text = "Процедура А()\n\tТекст = \"ВЫБРАТЬ\n\t|\tПродажи.Регистратор.Номер,\n\t|\tПродажи.Регистратор.Ссылка,\n\t|\tВЫРАЗИТЬ(Продажи.Регистратор КАК Документ.Продажа).Дата,\n\t|\tЗ.Основание.Дата,\n\t|\tЗ.Продажа.Дата\n\t|ИЗ\n\t|\tРегистрНакопления.Продажи КАК Продажи,\n\t|\tСправочник.Заказы КАК З\";\nКонецПроцедуры\n";
    let got = found(text);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[0].starts_with("Поле \"Продажи.Регистратор.Номер\" получено через точку от поля составного типа: запрос соединится с таблицами всех 2 его типов. Получите его через ВЫРАЗИТЬ(Продажи.Регистратор КАК Документ."), "{}", got[0]);
    assert!(got[1].contains("З.Основание.Дата") && got[1].ends_with(").Дата"), "{}", got[1]);
}

#[test]
fn temp_table_used_twice_without_index() {
    let text = "Процедура А()\n\tТекст = \"ВЫБРАТЬ Т.Ссылка КАК Ссылка, Т.Сумма КАК Сумма ПОМЕСТИТЬ ВТ ИЗ Справочник.Заказы КАК Т;\n\t|ВЫБРАТЬ Т.Ссылка, Т.Сумма ПОМЕСТИТЬ ВТИ ИЗ Справочник.Заказы КАК Т ИНДЕКСИРОВАТЬ ПО Ссылка;\n\t|ВЫБРАТЬ А.Ссылка ИЗ Справочник.Заказы КАК А ЛЕВОЕ СОЕДИНЕНИЕ ВТ КАК В ПО А.Ссылка = В.Ссылка ЛЕВОЕ СОЕДИНЕНИЕ ВТИ КАК И ПО А.Ссылка = И.Ссылка;\n\t|ВЫБРАТЬ А.Ссылка ИЗ Справочник.Заказы КАК А ВНУТРЕННЕЕ СОЕДИНЕНИЕ ВТ КАК В ПО А.Ссылка = В.Ссылка ВНУТРЕННЕЕ СОЕДИНЕНИЕ ВТИ КАК И ПО А.Ссылка = И.Ссылка\";\nКонецПроцедуры\n";
    let path = format!("{}/tests/meta-composite/CommonModules/М/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR"));
    let m = Module::parse(path, text);
    let got: Vec<String> = bsl_check::check(&m, &["TempTableWithoutIndex".to_string()]).into_iter().filter(|d| d.code == "TempTableWithoutIndex").map(|d| d.message).collect();
    assert_eq!(got, vec!["Временная таблица \"ВТ\" используется в 2 соединениях и отборах, но создана без индекса: если она большая, добавьте ИНДЕКСИРОВАТЬ ПО Ссылка"]);
}

#[test]
fn english_query_gets_an_english_hint() {
    let text = "Procedure A()\n\tText = \"SELECT\n\t|\tS.Recorder.Number\n\t|FROM\n\t|\tAccumulationRegister.Продажи AS S\";\nEndProcedure\n";
    let got = found(text);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("CAST(S.Recorder AS Document."), "{}", got[0]);
}
