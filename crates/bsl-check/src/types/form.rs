//! The context of a form module (`Forms/Форма/Ext/Form/Module.bsl` of an XML dump with `Form.xml` next to it,
//! `Forms/Форма/Module.bsl` with `Form.form` of EDT): the form's attributes with their types and its items
//! with their kinds, for `Реквизит`, `ЭтаФорма.Реквизит` and `Элементы.Имя`.
//!
//! Only the form file is read. A name the file does not have stays unknown (items and attributes may be
//! added by code), so nothing is reported on it.
use super::meta::{self, all, first};
use super::{Ty, TySet};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// A type of a form attribute as the form file writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Raw {
    /// A primitive or a reference: `Строка`, `СправочникСсылка.Валюты`.
    Ty(Ty),
    /// The object of the configuration (`СправочникОбъект.Валюты`): form data with its attributes.
    Object(String),
    /// A table (`ТаблицаЗначений`): form data collection with these columns.
    Table(BTreeMap<String, TySet>),
    Tree,
    List,
    DynamicList,
    /// A type the check does not read.
    Unknown,
}

#[derive(Clone, Debug, Default)]
pub struct Form {
    /// Attribute name → its types.
    pub attrs: Vec<(String, Vec<Raw>)>,
    /// Item name → the platform type of its kind (`ПолеФормы`, `ГруппаФормы`, ...).
    pub items: Vec<(String, &'static str)>,
}

/// The form file of a form module, if the path is one.
pub fn form_file(module: &str) -> Option<PathBuf> {
    let p = Path::new(module);
    if !p.file_name()?.to_str()?.eq_ignore_ascii_case("Module.bsl") {
        return None;
    }
    let dir = p.parent()?;
    // XML dump: <Форма>/Ext/Form/Module.bsl and <Форма>/Ext/Form.xml
    if dir.file_name()?.to_str()? == "Form" {
        let f = dir.parent()?.join("Form.xml");
        if f.is_file() {
            return Some(f);
        }
    }
    // EDT: <Форма>/Module.bsl and <Форма>/Form.form
    let f = dir.join("Form.form");
    f.is_file().then_some(f)
}

/// The form of a module (read once per run); `None` — not a form module.
pub fn for_module(module: &str) -> Option<Arc<Form>> {
    static ALL: OnceLock<Mutex<HashMap<PathBuf, Arc<Form>>>> = OnceLock::new();
    let file = form_file(module)?;
    let all = ALL.get_or_init(Default::default);
    if let Some(f) = all.lock().ok()?.get(&file) {
        return Some(f.clone());
    }
    let text = std::fs::read_to_string(&file).ok()?;
    let f = Arc::new(if file.extension().is_some_and(|e| e == "form") { read_edt(&text) } else { read_xml(&text) });
    all.lock().ok()?.insert(file, f.clone());
    Some(f)
}

/// The platform type of an item of the XML dump by its tag.
fn xml_item_kind(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "Button" => "КнопкаФормы",
        "Table" => "ТаблицаФормы",
        "UsualGroup" | "Pages" | "Page" | "ColumnGroup" | "ButtonGroup" | "CommandBar" | "Popup" | "ContextMenu" | "AutoCommandBar" => "ГруппаФормы",
        "LabelDecoration" | "PictureDecoration" | "ExtendedTooltip" => "ДекорацияФормы",
        t if t.ends_with("Field") => "ПолеФормы",
        _ => return None,
    })
}

/// The value of `name="..."` in an opening tag.
fn attr_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let e = tag[i..].find('"')?;
    Some(&tag[i..i + e])
}

/// `<Tag name="X" ...>body</Tag>` blocks of a tag with their names (the tag does not nest).
fn named_blocks<'a>(text: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let (open, close) = (format!("<{tag} "), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(&open) {
        let s = at + i;
        let Some(gt) = text[s..].find('>') else { break };
        let head = &text[s..s + gt];
        let name = attr_value(head, "name").unwrap_or("");
        if head.ends_with('/') {
            out.push((name, ""));
            at = s + gt + 1;
            continue;
        }
        let body = s + gt + 1;
        let Some(e) = text[body..].find(&close) else { break };
        out.push((name, &text[body..body + e]));
        at = body + e + close.len();
    }
    out
}

fn xml_raw(t: &str, columns: &str) -> Raw {
    let t = t.trim();
    match t {
        "v8:ValueTable" => return Raw::Table(xml_columns(columns)),
        "v8:ValueTree" => return Raw::Tree,
        "v8:ValueListType" => return Raw::List,
        "cfg:DynamicList" => return Raw::DynamicList,
        _ => {}
    }
    if let Some(x) = t.strip_prefix("cfg:") {
        if let Some((k, _)) = x.split_once('.') {
            if let Some(ru) = meta::russian_kind(k) {
                if meta::split_type(&format!("{ru}.x")).is_some_and(|s| s.1 == meta::Role::Object) {
                    return Raw::Object(super::canon(x));
                }
            }
        }
        // an external data processor's object, a defined type...: form data of unknown attributes
        if x.contains("Object.") {
            return Raw::Object(String::new());
        }
    }
    meta::xml_type(t).map(Raw::Ty).unwrap_or(Raw::Unknown)
}

fn xml_columns(text: &str) -> BTreeMap<String, TySet> {
    let mut out = BTreeMap::new();
    for (name, body) in named_blocks(text, "Column") {
        out.insert(name.to_string(), to_set(all(first(body, "Type"), "v8:Type").into_iter().map(|t| xml_raw(t, "")).collect()));
    }
    out
}

/// A primitive or reference type set from raw types (anything else: not known).
fn to_set(raws: Vec<Raw>) -> TySet {
    let mut s = TySet::default();
    for r in raws {
        match r {
            Raw::Ty(t) => s.tys.push(t),
            _ => return TySet::any(),
        }
    }
    if s.tys.is_empty() {
        s.any = true;
    }
    s
}

/// The form file of an XML dump (`Form.xml`).
pub fn read_xml(text: &str) -> Form {
    let mut f = Form::default();
    let attrs_at = text.find("<Attributes>").unwrap_or(text.len());
    // the items: every `<Tag name="..." id="...">` before the attributes
    let items = &text[..attrs_at];
    let mut at = 0;
    while let Some(i) = items[at..].find('<') {
        let s = at + i + 1;
        let tag: String = items[s..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        at = s;
        let Some(kind) = xml_item_kind(&tag) else { continue };
        let Some(gt) = items[s..].find('>') else { break };
        if let Some(name) = attr_value(&items[s..s + gt], "name") {
            f.items.push((name.to_string(), kind));
        }
    }
    let attrs = text[attrs_at..].split("</Attributes>").next().unwrap_or("");
    for (name, body) in named_blocks(attrs, "Attribute") {
        if name.is_empty() {
            continue;
        }
        let columns = first(body, "Columns");
        let types = all(first(body, "Type"), "v8:Type").into_iter().map(|t| xml_raw(t, columns)).collect();
        f.attrs.push((name.to_string(), types));
    }
    f
}

fn edt_raw(t: &str, columns: &[&str]) -> Raw {
    let t = t.trim();
    match t {
        "ValueTable" => {
            let mut cols = BTreeMap::new();
            for c in columns {
                let n = first(c, "name");
                if !n.is_empty() {
                    cols.insert(n.to_string(), to_set(all(first(c, "valueType"), "types").into_iter().map(|t| edt_raw(t, &[])).collect()));
                }
            }
            return Raw::Table(cols);
        }
        "ValueTree" => return Raw::Tree,
        "ValueList" => return Raw::List,
        "DynamicList" => return Raw::DynamicList,
        _ => {}
    }
    if let Some((k, _)) = t.split_once('.') {
        if let Some(ru) = meta::russian_kind(k) {
            if meta::split_type(&format!("{ru}.x")).is_some_and(|s| s.1 == meta::Role::Object) {
                return Raw::Object(super::canon(t));
            }
        }
        if k.ends_with("Object") {
            return Raw::Object(String::new());
        }
    }
    meta::mdo_type(t).map(Raw::Ty).unwrap_or(Raw::Unknown)
}

/// The form file of EDT (`Form.form`).
pub fn read_edt(text: &str) -> Form {
    let mut f = Form::default();
    // the items: `<items xsi:type="form:FormField">` and the name that follows; tooltips and menus have names too
    for (open, kind) in [
        ("<items xsi:type=\"form:FormField\">", "ПолеФормы"),
        ("<items xsi:type=\"form:Button\">", "КнопкаФормы"),
        ("<items xsi:type=\"form:Table\">", "ТаблицаФормы"),
        ("<items xsi:type=\"form:FormGroup\">", "ГруппаФормы"),
        ("<items xsi:type=\"form:Decoration\">", "ДекорацияФормы"),
        ("<extendedTooltip>", "ДекорацияФормы"),
        ("<contextMenu>", "ГруппаФормы"),
        ("<autoCommandBar>", "ГруппаФормы"),
    ] {
        let mut at = 0;
        while let Some(i) = text[at..].find(open) {
            let s = at + i + open.len();
            at = s;
            let rest = text[s..].trim_start();
            if let Some(r) = rest.strip_prefix("<name>") {
                if let Some(e) = r.find("</name>") {
                    f.items.push((r[..e].to_string(), kind));
                }
            }
        }
    }
    // the attributes: top-level `<attributes>` blocks
    for a in all(text, "attributes") {
        let name = first(a, "name");
        if name.is_empty() {
            continue;
        }
        let columns = all(a, "columns");
        let types = all(first(a, "valueType"), "types").into_iter().map(|t| edt_raw(t, &columns)).collect();
        f.attrs.push((name.to_string(), types));
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_form_of_the_dump() {
        let x = r#"<Form><AutoCommandBar name="ФормаКоманднаяПанель" id="-1"/><ChildItems>
<UsualGroup name="Группа" id="1"><ExtendedTooltip name="ГруппаРасширеннаяПодсказка" id="2"/><ChildItems>
<InputField name="Сумма" id="3"><DataPath>Сумма</DataPath></InputField>
<Table name="Товары" id="4"><ChildItems><InputField name="ТоварыЦена" id="5"/></ChildItems></Table>
<Button name="Записать" id="6"/></ChildItems></UsualGroup></ChildItems>
<Attributes><Attribute name="Объект" id="1"><Type><v8:Type>cfg:CatalogObject.Валюты</v8:Type></Type><MainAttribute>true</MainAttribute></Attribute>
<Attribute name="Сумма" id="2"><Type><v8:Type>xs:decimal</v8:Type><v8:NumberQualifiers><v8:Digits>15</v8:Digits></v8:NumberQualifiers></Type></Attribute>
<Attribute name="Товары" id="3"><Type><v8:Type>v8:ValueTable</v8:Type></Type><Columns>
<Column name="Цена" id="1"><Type><v8:Type>xs:decimal</v8:Type></Type></Column><Column name="Имя" id="2"><Type><v8:Type>xs:string</v8:Type></Type></Column></Columns></Attribute>
<Attribute name="Внешний" id="4"><Type><v8:Type>cfg:ExternalDataProcessorObject.Х</v8:Type></Type></Attribute>
</Attributes><Commands><Command name="Команда" id="1"/></Commands></Form>"#;
        let f = read_xml(x);
        let items: Vec<(&str, &str)> = f.items.iter().map(|(n, k)| (n.as_str(), *k)).collect();
        assert_eq!(items, [("ФормаКоманднаяПанель", "ГруппаФормы"), ("Группа", "ГруппаФормы"), ("ГруппаРасширеннаяПодсказка", "ДекорацияФормы"), ("Сумма", "ПолеФормы"), ("Товары", "ТаблицаФормы"), ("ТоварыЦена", "ПолеФормы"), ("Записать", "КнопкаФормы")]);
        assert_eq!(f.attrs[0], ("Объект".into(), vec![Raw::Object("СправочникОбъект.Валюты".into())]));
        assert_eq!(f.attrs[1].1, [Raw::Ty(Ty::named("Число"))]);
        match &f.attrs[2].1[0] {
            Raw::Table(c) => assert_eq!((c["Цена"].text(), c["Имя"].text()), ("Число".into(), "Строка".into())),
            x => panic!("{x:?}"),
        }
        assert_eq!(f.attrs[3].1, [Raw::Object(String::new())]);
    }

    #[test]
    fn reads_a_form_of_edt() {
        let x = r#"<form:Form><items xsi:type="form:FormField"><name>Поле</name><id>1</id><extendedTooltip><name>ПолеПодсказка</name></extendedTooltip></items>
<items xsi:type="form:FormGroup"><name>Группа</name><items xsi:type="form:Button"><name>Кнопка</name></items></items>
<attributes><name>Объект</name><valueType><types>DataProcessorObject.Обработка</types></valueType><main>true</main></attributes>
<attributes><name>Текст</name><valueType><types>String</types></valueType></attributes>
<attributes><name>Таблица</name><valueType><types>ValueTable</types></valueType><columns><name>К</name><valueType><types>Number</types></valueType></columns></attributes>
</form:Form>"#;
        let f = read_edt(x);
        let mut items: Vec<(&str, &str)> = f.items.iter().map(|(n, k)| (n.as_str(), *k)).collect();
        items.sort();
        assert_eq!(items, [("Группа", "ГруппаФормы"), ("Кнопка", "КнопкаФормы"), ("Поле", "ПолеФормы"), ("ПолеПодсказка", "ДекорацияФормы")]);
        assert_eq!(f.attrs[0].1, [Raw::Object("ОбработкаОбъект.Обработка".into())]);
        assert_eq!(f.attrs[1].1, [Raw::Ty(Ty::named("Строка"))]);
        assert!(matches!(&f.attrs[2].1[0], Raw::Table(c) if c["К"].text() == "Число"));
    }
}
