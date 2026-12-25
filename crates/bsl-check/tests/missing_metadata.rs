//! QueryToMissingMetadata: placeholders and words the module replaces are not objects.
use bsl_check::Module;

#[test]
fn placeholders_are_skipped() {
    let path = format!("{}/tests/bslls-meta/designer/CommonModules/Y/Ext/Module.bsl", env!("CARGO_MANIFEST_DIR"));
    let text = "Процедура А()\n\tТекст = \"ВЫБРАТЬ Т.Поле ИЗ Документ.%ИмяДокумента КАК Т\";\n\tТекст = \"ВЫБРАТЬ Т.Поле ИЗ Документ.ИмяДокумента КАК Т\";\n\tТекст = СтрЗаменить(Текст, \"ИмяДокумента\", \"Заказ\");\n\tТекст = \"ВЫБРАТЬ Т.Поле ИЗ Справочник.Нет КАК Т ГДЕ Т.Ссылка ССЫЛКА Справочник.ТожеНет\";\n\tТекст = \"ВЫБРАТЬ ВЫРАЗИТЬ(Т.Поле КАК Справочник.Справочник1) ИЗ РегистрСведений.РегистрСведений1 КАК Т\";\nКонецПроцедуры\n";
    let m = Module::parse(path, text);
    let got: Vec<String> = bsl_check::check(&m, &["QueryToMissingMetadata".to_string()]).into_iter().filter(|d| d.code == "QueryToMissingMetadata").map(|d| d.message).collect();
    assert_eq!(
        got,
        vec![
            "Исправьте обращение к несуществующему метаданному \"Справочник.Нет\" в запросе",
            "Исправьте обращение к несуществующему метаданному \"Справочник.ТожеНет\" в запросе",
        ]
    );
}
