//! UnusedLocalVariable as BSL LS reports it on real code: a loop variable, a region with the variable's
//! name, a module variable hidden by a parameter, a form's attributes and properties.
use bsl_check::{rules, Module};

fn names(path: &str, text: &str) -> Vec<String> {
    let m = Module::parse(path, text);
    let r = rules::find("UnusedLocalVariable").unwrap();
    (r.check)(&m, r).into_iter().map(|d| d.message.rsplit(' ').next().unwrap().to_string()).collect()
}

#[test]
fn as_bsl_ls() {
    let text = "#Область А\nПерем Автозапуск;\nПерем Б;\n#КонецОбласти\n#Область Автозапуск\nПроцедура П1()\n\tАвтозапуск = Истина;\n\
                \tДля Номер = 1 По 3 Цикл\n\t\tСообщить(1);\n\tКонецЦикла;\n\tДля Н = 1 По 3 Цикл\n\t\tСообщить(Н);\n\tКонецЦикла;\n\tБ = 1;\nКонецПроцедуры\n\
                #КонецОбласти\nПроцедура П2(Б)\n\tСообщить(Б);\nКонецПроцедуры\n";
    assert_eq!(names("m.bsl", text), ["Автозапуск", "Б", "Номер"]);
}

#[test]
fn form_attributes_and_properties() {
    let dir = std::env::temp_dir().join(format!("bslcheck-form-{}", std::process::id()));
    let f = dir.join("DataProcessors/Д/Forms/Форма");
    std::fs::create_dir_all(&f).unwrap();
    std::fs::write(f.join("Form.form"), "<form>\n  <attributes>\n    <name>Склад</name>\n  </attributes>\n</form>\n").unwrap();
    let module = f.join("Module.bsl");
    let text = "Процедура П()\n\tСклад = 1;\n\tЗаголовок = \"х\";\n\tЛишняя = 2;\nКонецПроцедуры\n";
    assert_eq!(names(&module.to_string_lossy(), text), ["Лишняя"]);
    std::fs::remove_dir_all(&dir).ok();
}
