//! ED-2b: types of the values in a module along a chain of calls, for completion, hints and F1.
//! A value is an object of the project's metadata (a manager, a reference, an object, a selection, the
//! form's main attribute), a tabular section or its row, or a type of the platform's help. Objects come with
//! their attributes and tabular sections, read from the XML of a Designer dump or the `.mdo` of EDT.
//!
//! `Справочники.Товары.СоздатьЭлемент()` → the object of «Товары»; `.Ссылка` → its reference;
//! `.Поставщик` (a catalog reference attribute) → the reference of «Контрагенты»; `.Товары` → the tabular
//! section; `.Добавить()` → its row. A variable takes the type of what it was last given.

use crate::querybuild::{self as qb, Field, ObjectMeta};
use crate::synhelp::Help;
use std::collections::BTreeMap;
use std::path::Path;

/// What a value of an object of metadata is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// `Справочники.Товары`.
    Manager,
    /// `СправочникСсылка.Товары`.
    Ref,
    /// `СправочникОбъект.Товары` (also `ЭтотОбъект` in the object module).
    Object,
    /// `СправочникВыборка.Товары`.
    Selection,
    /// `Объект` of a form: the data of the object in the form.
    FormData,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    /// A type of the platform's help (`Массив`, `Запрос`).
    Help(String),
    /// An object of metadata: its folder (`Catalogs`), name and form.
    Obj { folder: String, name: String, form: Form },
    /// A tabular section of an object.
    Rows { folder: String, name: String, section: String },
    /// A row of a tabular section.
    Row { folder: String, name: String, section: String },
}

/// The folders whose objects have attributes a module reaches.
pub const FOLDERS: &[&str] = &[
    "Catalogs",
    "Documents",
    "ChartsOfCharacteristicTypes",
    "ChartsOfAccounts",
    "ChartsOfCalculationTypes",
    "ExchangePlans",
    "BusinessProcesses",
    "Tasks",
    "DataProcessors",
    "Reports",
];

/// The objects of a project with their attributes: folder → name → metadata.
#[derive(Clone, Debug, Default)]
pub struct Objects(pub BTreeMap<String, BTreeMap<String, ObjectMeta>>);

impl Objects {
    /// An object by folder and name (any case): its name as written and its metadata.
    pub fn get(&self, folder: &str, name: &str) -> Option<(&String, &ObjectMeta)> {
        let n = name.to_lowercase();
        self.0.get(folder)?.iter().find(|(k, _)| k.to_lowercase() == n)
    }

    pub fn insert(&mut self, folder: &str, name: &str, m: ObjectMeta) {
        self.0.entry(folder.to_string()).or_default().insert(name.to_string(), m);
    }

    /// The objects of a configuration: `<root>/<Folder>/<Name>.xml` (Designer) or
    /// `<root>/src/<Folder>/<Name>/<Name>.mdo` (EDT).
    pub fn scan(root: &Path, edt: bool) -> Objects {
        let mut out = Objects::default();
        for folder in FOLDERS {
            let dir = if edt { root.join("src").join(folder) } else { root.join(folder) };
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if edt {
                    if let Ok(t) = std::fs::read_to_string(e.path().join(format!("{n}.mdo"))) {
                        out.insert(folder, &n, mdo_meta(&t));
                    }
                } else if let Some(name) = n.strip_suffix(".xml") {
                    if let Ok(t) = std::fs::read_to_string(e.path()) {
                        out.insert(folder, name, qb::object_meta(&t));
                    }
                }
            }
        }
        out
    }
}

/// The attributes and tabular sections of an object from its `.mdo` (EDT).
pub fn mdo_meta(text: &str) -> ObjectMeta {
    let lines: Vec<&str> = text.split('\n').collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let end_of = |i: usize, tag: &str| {
        let d = indent(lines[i]);
        let close = format!("</{tag}>");
        (i + 1..lines.len()).find(|&k| lines[k].trim() == close && indent(lines[k]) == d).unwrap_or(lines.len() - 1)
    };
    let first = |from: usize, to: usize, tag: &str| {
        let (o, c) = (format!("<{tag}>"), format!("</{tag}>"));
        (from..to).find_map(|k| lines[k].trim().strip_prefix(o.as_str()).and_then(|x| x.strip_suffix(c.as_str())).map(str::to_string))
    };
    let field = |i: usize, e: usize| Field { name: first(i, e, "name").unwrap_or_default(), ty: first(i, e, "types").map(|t| type_words(&t)).unwrap_or_default() };
    let mut m = ObjectMeta::default();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        if (t.starts_with("<attributes ") || t == "<attributes>") && !t.ends_with("/>") {
            let e = end_of(i, "attributes");
            m.attributes.push(field(i, e));
            i = e;
        } else if (t.starts_with("<tabularSections ") || t == "<tabularSections>") && !t.ends_with("/>") {
            let e = end_of(i, "tabularSections");
            let name = first(i, e, "name").unwrap_or_default();
            let mut fields = Vec::new();
            let mut k = i + 1;
            while k < e {
                let tk = lines[k].trim_start();
                if (tk.starts_with("<attributes ") || tk == "<attributes>") && !tk.ends_with("/>") {
                    let ke = end_of(k, "attributes");
                    fields.push(field(k, ke));
                    k = ke;
                }
                k += 1;
            }
            m.sections.push((name, fields));
            i = e;
        }
        i += 1;
    }
    m
}

/// A type of the dump or EDT in words, as the query builder shows it (`CatalogRef.X` → `Справочник X`).
pub fn type_words(t: &str) -> String {
    let t = t.split_once(':').map(|x| x.1).unwrap_or(t);
    match t {
        "boolean" | "Boolean" => "Булево".into(),
        "string" | "String" => "Строка".into(),
        "decimal" | "Number" => "Число".into(),
        "dateTime" | "Date" => "Дата".into(),
        _ => t.replace("CatalogRef.", "Справочник ").replace("DocumentRef.", "Документ ").replace("EnumRef.", "Перечисление "),
    }
}

const REFS: &[(&str, &str)] = &[
    ("Справочник ", "Catalogs"),
    ("Документ ", "Documents"),
    ("ChartOfCharacteristicTypesRef.", "ChartsOfCharacteristicTypes"),
    ("ChartOfAccountsRef.", "ChartsOfAccounts"),
    ("ChartOfCalculationTypesRef.", "ChartsOfCalculationTypes"),
    ("ExchangePlanRef.", "ExchangePlans"),
    ("BusinessProcessRef.", "BusinessProcesses"),
    ("TaskRef.", "Tasks"),
];

/// The value of an attribute of this type: a reference to an object of the project.
pub fn field_ty(ty: &str) -> Option<Ty> {
    REFS.iter().find_map(|(p, folder)| ty.strip_prefix(p).map(|n| Ty::Obj { folder: folder.to_string(), name: n.trim().to_string(), form: Form::Ref }))
}

/// The Russian prefix of the help types of a folder (`СправочникОбъект.<Имя справочника>`).
fn help_prefix(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "Catalogs" => "Справочник",
        "Documents" => "Документ",
        "ChartsOfCharacteristicTypes" => "ПланВидовХарактеристик",
        "ChartsOfAccounts" => "ПланСчетов",
        "ChartsOfCalculationTypes" => "ПланВидовРасчета",
        "ExchangePlans" => "ПланОбмена",
        "BusinessProcesses" => "БизнесПроцесс",
        "Tasks" => "Задача",
        "DataProcessors" => "Обработка",
        "Reports" => "Отчет",
        _ => return None,
    })
}

/// The name of the help type of a value, if the help has one.
pub fn help_name(ty: &Ty, help: &Help) -> Option<String> {
    let starting = |p: &str| help.types_starting(p).first().map(|x| x.name.clone());
    match ty {
        Ty::Help(t) => Some(t.clone()),
        Ty::Obj { folder, form, .. } => match (folder.as_str(), form) {
            ("ExternalDataProcessors", Form::Object) => Some("ВнешняяОбработка".into()),
            ("ExternalReports", Form::Object) => Some("ВнешнийОтчет".into()),
            (_, Form::FormData) => starting("ДанныеФормыСтруктура"),
            (f, form) => {
                let p = help_prefix(f)?;
                let w = match form {
                    Form::Manager => "Менеджер",
                    Form::Ref => "Ссылка",
                    Form::Object => "Объект",
                    Form::Selection => "Выборка",
                    Form::FormData => unreachable!(),
                };
                starting(&format!("{p}{w}"))
            }
        },
        Ty::Rows { .. } => help.type_named("Табличная часть").map(|x| x.name.clone()),
        Ty::Row { .. } => starting("Строка табличной части"),
    }
}

/// The fields of an object: the standard ones of its kind, then its own attributes.
pub fn object_fields(folder: &str, name: &str, m: &ObjectMeta) -> Vec<Field> {
    if qb::table_prefix(folder).is_some() {
        qb::tables_of(folder, name, m).into_iter().next().map(|t| t.fields).unwrap_or_default()
    } else {
        m.attributes.clone()
    }
}

fn is(m: &str, any: &[&str]) -> bool {
    any.iter().any(|x| m == *x)
}

/// The type of `member` of a value of type `ty` (`Имя` or `Имя()` for a call).
pub fn member_ty(ty: &Ty, member: &str, objs: &Objects) -> Option<Ty> {
    let call = member.ends_with("()");
    let m = member.trim_end_matches("()").to_lowercase();
    match ty {
        Ty::Help(_) => None,
        Ty::Obj { folder, name, form } => {
            let obj = |form| Some(Ty::Obj { folder: folder.clone(), name: name.clone(), form });
            match form {
                Form::Manager if call => {
                    if m.starts_with("создать") || m.starts_with("create") {
                        obj(Form::Object)
                    } else if is(&m, &["выбрать", "select", "выбратьиерархически", "selecthierarchically"]) {
                        obj(Form::Selection)
                    } else if m.starts_with("найтипо") || m.starts_with("findby") || is(&m, &["получитьссылку", "getref", "пустаяссылка", "emptyref"]) {
                        obj(Form::Ref)
                    } else {
                        None
                    }
                }
                // a predefined item of a catalog or a chart
                Form::Manager => objs.get(folder, name).is_some().then(|| Ty::Obj { folder: folder.clone(), name: name.clone(), form: Form::Ref }),
                _ if call => is(&m, &["получитьобъект", "getobject", "скопировать", "copy"]).then(|| Ty::Obj { folder: folder.clone(), name: name.clone(), form: Form::Object }),
                _ => {
                    if is(&m, &["ссылка", "ref"]) {
                        return obj(Form::Ref);
                    }
                    if is(&m, &["родитель", "parent"]) {
                        return obj(Form::Ref);
                    }
                    let (oname, meta) = objs.get(folder, name)?;
                    if let Some(f) = object_fields(folder, oname, meta).iter().find(|f| f.name.to_lowercase() == m) {
                        return field_ty(&f.ty);
                    }
                    let (s, _) = meta.sections.iter().find(|(s, _)| s.to_lowercase() == m)?;
                    Some(Ty::Rows { folder: folder.clone(), name: oname.clone(), section: s.clone() })
                }
            }
        }
        Ty::Rows { folder, name, section } => (call && is(&m, &["добавить", "add", "вставить", "insert", "получить", "get", "найти", "find"]))
            .then(|| Ty::Row { folder: folder.clone(), name: name.clone(), section: section.clone() }),
        Ty::Row { folder, name, section } => {
            let (_, meta) = objs.get(folder, name)?;
            let (_, fields) = meta.sections.iter().find(|(s, _)| s == section)?;
            fields.iter().find(|f| f.name.to_lowercase() == m).and_then(|f| field_ty(&f.ty))
        }
    }
}

/// The value a `Для Каждого … Из` takes from a collection of type `ty`.
pub fn item_of(ty: &Ty) -> Option<Ty> {
    match ty {
        Ty::Rows { folder, name, section } => Some(Ty::Row { folder: folder.clone(), name: name.clone(), section: section.clone() }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn objs() -> Objects {
        let mut o = Objects::default();
        o.insert(
            "Documents",
            "Заказ",
            ObjectMeta {
                attributes: vec![Field { name: "Контрагент".into(), ty: "Справочник Контрагенты".into() }],
                sections: vec![("Товары".into(), vec![Field { name: "Номенклатура".into(), ty: "Справочник Номенклатура".into() }, Field { name: "Цена".into(), ty: "Число".into() }])],
                ..Default::default()
            },
        );
        o.insert("Catalogs", "Контрагенты", ObjectMeta { attributes: vec![Field { name: "ИНН".into(), ty: "Строка".into() }], ..Default::default() });
        o
    }

    #[test]
    fn types_along_a_chain() {
        let o = objs();
        let mgr = Ty::Obj { folder: "Documents".into(), name: "Заказ".into(), form: Form::Manager };
        let doc = member_ty(&mgr, "СоздатьДокумент()", &o).unwrap();
        assert_eq!(doc, Ty::Obj { folder: "Documents".into(), name: "Заказ".into(), form: Form::Object });
        assert_eq!(member_ty(&doc, "Контрагент", &o), Some(Ty::Obj { folder: "Catalogs".into(), name: "Контрагенты".into(), form: Form::Ref }));
        let rows = member_ty(&doc, "товары", &o).unwrap();
        let row = member_ty(&rows, "Добавить()", &o).unwrap();
        assert_eq!(item_of(&rows), Some(row.clone()));
        assert_eq!(member_ty(&row, "Номенклатура", &o), Some(Ty::Obj { folder: "Catalogs".into(), name: "Номенклатура".into(), form: Form::Ref }));
        assert_eq!(member_ty(&row, "Цена", &o), None);
        assert_eq!(member_ty(&mgr, "Выбрать()", &o).map(|t| matches!(t, Ty::Obj { form: Form::Selection, .. })), Some(true));
        let r = member_ty(&doc, "Ссылка", &o).unwrap();
        assert_eq!(member_ty(&r, "ПолучитьОбъект()", &o), Some(doc));
    }

    /// The objects of the test configuration (a Designer dump).
    #[test]
    fn objects_of_a_dump() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/cfg83");
        let o = Objects::scan(&root, false);
        let (_, m) = o.get("Catalogs", "номенклатура").unwrap();
        assert!(m.attributes.iter().any(|f| f.name == "Цена"), "{m:?}");
        assert!(o.0.get("Documents").is_some_and(|d| d.values().any(|m| !m.attributes.is_empty())));
    }

    #[test]
    fn attributes_of_edt() {
        let mdo = "<mdclass:Catalog>\n  <name>Товары</name>\n  <attributes uuid=\"1\">\n    <name>Поставщик</name>\n    <type>\n      <types>CatalogRef.Контрагенты</types>\n    </type>\n  </attributes>\n  <tabularSections uuid=\"2\">\n    <name>Цены</name>\n    <attributes uuid=\"3\">\n      <name>Цена</name>\n      <type>\n        <types>Number</types>\n      </type>\n    </attributes>\n  </tabularSections>\n</mdclass:Catalog>\n";
        let m = mdo_meta(mdo);
        assert_eq!(m.attributes, vec![Field { name: "Поставщик".into(), ty: "Справочник Контрагенты".into() }]);
        assert_eq!(m.sections, vec![("Цены".to_string(), vec![Field { name: "Цена".into(), ty: "Число".into() }])]);
    }
}
