use std::fs;
use std::path::{Path, PathBuf};

use onec_mcp::dump::Dump;

fn cfg83() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83")
}

const CONFIGURATION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses">
 <Configuration uuid="0"><Properties><Name>Тест</Name></Properties>
  <ChildObjects><CommonModule>Общий</CommonModule><Catalog>Кассы</Catalog></ChildObjects>
 </Configuration>
</MetaDataObject>"#;

const CATALOG: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<MetaDataObject xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable">
 <Catalog uuid="1">
  <Properties><Name>Кассы</Name><Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>Кассы</v8:content></v8:item></Synonym></Properties>
  <ChildObjects>
   <Attribute uuid="2"><Properties><Name>Валюта</Name><Synonym><v8:item><v8:lang>en</v8:lang><v8:content>Currency</v8:content></v8:item></Synonym>
     <Type><v8:Type>cfg:CatalogRef.Валюты</v8:Type></Type></Properties></Attribute>
   <TabularSection uuid="3"><Properties><Name>Кассиры</Name></Properties>
     <ChildObjects><Attribute uuid="4"><Properties><Name>Кассир</Name><Type><v8:Type>xs:string</v8:Type></Type></Properties></Attribute></ChildObjects>
   </TabularSection>
   <Form>ФормаЭлемента</Form>
   <Template>Печать</Template>
  </ChildObjects>
 </Catalog>
</MetaDataObject>"#;

const FORM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Form xmlns="http://v8.1c.ru/8.3/xcf/logform" xmlns:v8="http://v8.1c.ru/8.1/data/core">
 <Events><Event name="OnCreateAtServer">ПриСозданииНаСервере</Event></Events>
 <ChildItems>
  <UsualGroup name="Шапка" id="1">
   <ChildItems>
    <InputField name="Наименование" id="2"><DataPath>Объект.Description</DataPath>
     <Events><Event name="OnChange">НаименованиеПриИзменении</Event></Events></InputField>
   </ChildItems>
  </UsualGroup>
  <Button name="Заполнить" id="3"><CommandName>Form.Command.Заполнить</CommandName></Button>
 </ChildItems>
 <Attributes>
  <Attribute name="Объект" id="1"><Type><v8:Type>cfg:CatalogObject.Кассы</v8:Type></Type><MainAttribute>true</MainAttribute></Attribute>
 </Attributes>
 <Commands><Command name="Заполнить" id="1"><Action>ЗаполнитьОбработка</Action></Command></Commands>
</Form>"#;

const OBJECT_MODULE: &str = "\u{feff}&НаСервере\nПроцедура Проверить(Отказ) Экспорт\n\tОтказ = Ложь;\nКонецПроцедуры\n\nФункция Сумма(А, Б)\n\tВозврат А + Б;\nКонецФункции\n";
const COMMON: &str = r#"Процедура Вызвать() Экспорт
	Кассы.Проверить(Истина);
	// Проверить(Ложь) в комментарии
	Итог = Сумма(1, 2);
	Т = "Проверить(""x"")"; // Сумма(3)
	З = "ВЫБРАТЬ
	|СУММА(А.Б) КАК В
	|ИЗ Т";
КонецПроцедуры
"#;

fn fixture() -> (tempfile::TempDir, Dump) {
    let t = tempfile::tempdir().unwrap();
    // own small dump, so the test does not depend on what testdata/cfg83 contains
    let root = t.path();
    fs::create_dir_all(root.join("Catalogs/Кассы/Ext")).unwrap();
    fs::write(root.join("Configuration.xml"), CONFIGURATION).unwrap();
    fs::write(root.join("Catalogs/Кассы.xml"), CATALOG).unwrap();
    fs::write(
        root.join("Catalogs/Кассы/Ext/ObjectModule.bsl"),
        OBJECT_MODULE,
    )
    .unwrap();
    let form = root.join("Catalogs/Кассы/Forms/ФормаЭлемента/Ext");
    fs::create_dir_all(form.join("Form")).unwrap();
    fs::write(form.join("Form.xml"), FORM).unwrap();
    fs::write(
        form.join("Form/Module.bsl"),
        "&НаКлиенте\nПроцедура ЗаполнитьОбработка(Команда)\nКонецПроцедуры\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("CommonModules/Общий/Ext")).unwrap();
    fs::write(root.join("CommonModules/Общий/Ext/Module.bsl"), COMMON).unwrap();
    let d = Dump::open(root).unwrap();
    (t, d)
}

#[test]
fn rejects_folder_without_configuration() {
    let t = tempfile::tempdir().unwrap();
    assert!(Dump::open(t.path()).is_err());
}

#[test]
fn lists_metadata_from_real_dump() {
    let d = Dump::open(cfg83()).unwrap();
    let all = d.list("", "").unwrap();
    assert!(all.iter().any(|i| i.full_name == "Document.ЗаказКлиента"));
    assert!(all.iter().any(|i| i.full_name == "Subsystem.Продажи"));
    let cats = d.list("Справочник", "").unwrap();
    assert!(cats.len() >= 4);
    assert!(cats.iter().all(|c| c.full_name.starts_with("Catalog.")));
    let kassy = cats
        .iter()
        .find(|c| c.full_name == "Catalog.Кассы")
        .unwrap();
    assert_eq!(kassy.synonym, "Кассы");
    assert_eq!(kassy.path, "Catalogs/Кассы.xml");
    let orders = d.list("document", "заказ").unwrap();
    assert!(
        orders
            .iter()
            .any(|o| o.full_name == "Document.ЗаказКлиента")
    );
    assert!(
        orders
            .iter()
            .all(|o| o.full_name.to_lowercase().contains("заказ")
                || o.synonym.to_lowercase().contains("заказ"))
    );
    assert!(d.list("НетТакого", "").is_err());
}

#[test]
fn object_details() {
    let (_t, d) = fixture();
    let o = d.object("Справочник.Кассы").unwrap();
    assert_eq!(o.full_name, "Catalog.Кассы");
    assert_eq!(o.fields.len(), 1);
    let (tag, f) = &o.fields[0];
    assert_eq!(
        (tag.as_str(), f.name.as_str(), f.synonym.as_str()),
        ("Attribute", "Валюта", "Currency")
    );
    assert_eq!(f.types, vec!["cfg:CatalogRef.Валюты"]);
    assert_eq!(o.tabular_sections[0].name, "Кассиры");
    assert_eq!(o.tabular_sections[0].attributes[0].types, vec!["xs:string"]);
    assert!(
        o.children
            .contains(&("Form".into(), "ФормаЭлемента".into()))
    );
    assert!(o.children.contains(&("Template".into(), "Печать".into())));
    assert!(
        o.modules
            .contains(&"Catalogs/Кассы/Ext/ObjectModule.bsl".to_string())
    );
    assert!(
        o.modules
            .contains(&"Catalogs/Кассы/Forms/ФормаЭлемента/Ext/Form/Module.bsl".to_string())
    );
    assert_eq!(
        o.forms,
        vec!["Catalogs/Кассы/Forms/ФормаЭлемента/Ext/Form.xml"]
    );
    assert!(d.object("Catalog.../x").is_err());
}

#[test]
fn reads_module_with_lines_and_ranges() {
    let (_t, d) = fixture();
    let all = d
        .read_module("Catalogs/Кассы/Ext/ObjectModule.bsl", 0, 0)
        .unwrap();
    assert!(
        all.starts_with("    1  &НаСервере\n"),
        "BOM must be stripped: {all:?}"
    );
    let part = d
        .read_module("Catalogs/Кассы/Ext/ObjectModule.bsl", 6, 7)
        .unwrap();
    assert_eq!(
        part,
        "    6  Функция Сумма(А, Б)\n    7  \tВозврат А + Б;\n"
    );
}

#[test]
fn paths_cannot_leave_the_dump() {
    let (_t, d) = fixture();
    assert!(d.read_module("../secret.bsl", 0, 0).is_err());
    assert!(d.read_module("/etc/passwd", 0, 0).is_err());
    assert!(d.form("../../x/Form.xml").is_err());
}

#[test]
fn search_with_glob() {
    let (_t, d) = fixture();
    let kassy = d
        .search(r"проверить\(", "Catalogs/Кассы/*", true, 100)
        .unwrap();
    assert_eq!(kassy.len(), 1);
    let only_common = d
        .search(r"проверить\(", "CommonModules/*", true, 100)
        .unwrap();
    assert_eq!(
        only_common.len(),
        3,
        "text search also sees comments and strings"
    );
    assert_eq!(only_common[0].line, 2);
    assert_eq!(d.search("Проверить", "", false, 1).unwrap().len(), 1);
    assert!(d.search("(", "", true, 10).is_err());
}

#[test]
fn finds_method_definitions_and_calls() {
    let (_t, d) = fixture();
    let (defs, calls) = d.find_method("Проверить", 100).unwrap();
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].path, "Catalogs/Кассы/Ext/ObjectModule.bsl");
    assert_eq!(defs[0].line, 2);
    assert!(defs[0].export);
    assert_eq!(defs[0].directive, "&НаСервере");
    assert_eq!(
        calls.len(),
        1,
        "comments and strings are skipped: {calls:?}"
    );
    assert_eq!(calls[0].path, "CommonModules/Общий/Ext/Module.bsl");
    let (defs, calls) = d.find_method("Сумма", 100).unwrap();
    assert!(!defs[0].export);
    assert_eq!(calls.len(), 1);
    assert!(d.find_method("a.*", 10).is_err());
}

#[test]
fn reads_form() {
    let (_t, d) = fixture();
    let f = d.form("Справочник.Кассы.Форма.ФормаЭлемента").unwrap();
    assert_eq!(f.path, "Catalogs/Кассы/Forms/ФормаЭлемента/Ext/Form.xml");
    assert_eq!(
        f.module.as_deref(),
        Some("Catalogs/Кассы/Forms/ФормаЭлемента/Ext/Form/Module.bsl")
    );
    assert_eq!(
        f.events,
        vec![("OnCreateAtServer".into(), "ПриСозданииНаСервере".into())]
    );
    assert_eq!(
        f.items,
        vec![
            "UsualGroup Шапка",
            "  InputField Наименование [Объект.Description] {OnChange=НаименованиеПриИзменении}",
            "Button Заполнить",
        ]
    );
    assert_eq!(
        f.attributes,
        vec![("Объект".into(), "cfg:CatalogObject.Кассы".into(), true)]
    );
    assert_eq!(
        f.commands,
        vec![("Заполнить".into(), "ЗаполнитьОбработка".into())]
    );
    let same = d
        .form("Catalogs/Кассы/Forms/ФормаЭлемента/Ext/Form.xml")
        .unwrap();
    assert_eq!(same.items, f.items);
}
