//! CompareWithBoolean as BSL LS sees types: a module variable set only to Булево, a parameter described as Булево.
use bsl_check::{rules, Module};

#[test]
fn module_variable_and_described_parameter() {
    let text = "Перем Загружена;\n\nПроцедура П1()\n\tЗагружена = Истина;\nКонецПроцедуры\n\n\
                Процедура П2()\n\tЕсли Загружена <> Истина Тогда\n\t\tВозврат;\n\tКонецЕсли;\nКонецПроцедуры\n\n\
                // Параметры:\n//   Флаг - Булево - признак\n//   Любое - Произвольный - что угодно\n\
                Процедура П3(Флаг, Любое) Экспорт\n\tА = Флаг = Истина;\n\tБ = Любое = Истина;\nКонецПроцедуры\n";
    let m = Module::parse("m.bsl", text);
    let r = rules::find("CompareWithBoolean").unwrap();
    let lines: Vec<usize> = (r.check)(&m, r).into_iter().map(|d| d.range.0 .0).collect();
    assert_eq!(lines, [7, 16]);
}
