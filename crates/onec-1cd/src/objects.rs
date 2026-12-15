//! Properties of a metadata object from its description in CONFIG: name, synonym, comment, its attributes,
//! tabular sections with their columns, dimensions and resources of registers, values of enumerations, with
//! the type of each one; the standard attributes the platform gives every object of the class.
use crate::brace::{self, Node};
use crate::config;
use crate::db::Db;
use crate::modules::{class_name, desc_lists, is_uuid};
use crate::Progress;
use anyhow::{bail, Result};
use std::collections::HashMap;

/// An attribute, a column, a dimension, a value of an enumeration…
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Item {
    pub name: String,
    pub synonym: String,
    pub comment: String,
    /// «Строка(50)», «Число(15,2)», «СправочникСсылка.Валюты»; empty where there is none (a value of an enumeration).
    pub typ: String,
    /// Columns of a tabular section.
    pub columns: Vec<Item>,
}

/// A group of items: «Реквизиты», «Табличные части», «Измерения»…
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Object {
    pub name: String,
    pub synonym: String,
    pub comment: String,
    pub groups: Vec<Group>,
}

/// What a list of a description holds, by its uuid (configurations of 8.3).
fn group_title(uuid: &str) -> Option<&'static str> {
    Some(match uuid {
        // attributes: catalogs, documents, charts, processing, reports, exchange plans, tasks, processes
        "cf4abea7-37b2-11d4-940f-008048da11f9"
        | "45e46cbc-3e24-4165-8b7b-cc98a6f80211"
        | "31182525-9346-4595-81f8-6f91a72ebe06"
        | "ec6bb5e5-b7a8-4d75-bec9-658107a699cf"
        | "7e7123e0-29e2-11d6-a3c7-0050bae0a776"
        | "1a1b4fea-e093-470d-94ff-1d2f16cda2ab"
        | "8ddfb495-c5fc-46b9-bdc5-bcf58341bff0"
        | "87c988de-ecbf-413b-87b0-b9516df05e28"
        | "6e65cbf5-daa8-4d8d-bef8-59723f4e5777"
        | "a2207540-1400-11d6-a3c7-0050bae0a776"
        | "b64d9a42-1642-11d6-a3c7-0050bae0a776"
        | "9d28ee33-9c7e-4a1b-8f13-50aa9b36607b"
        | "1b304764-e58b-4f6d-b3b8-a3bbb4c08d16"
        | "e97c0570-251c-4566-b0f1-4e0ba9e5a0bc"
        | "3e2d6b18-b9c3-11d5-b0fc-0050bae0a95d" => "Реквизиты",
        // tabular sections
        "932159f9-95b2-4e76-a8dd-8849fe5c5ded"
        | "21c53e09-8950-4b5e-a6a0-1054f1bbc274"
        | "54e36536-7863-42fd-bea3-c5edd3122fdc"
        | "2bcef0d1-0981-11d6-b9b8-0050bae0a95d"
        | "b077d780-29e2-11d6-a3c7-0050bae0a776"
        | "52293f4b-f98c-43ea-a80f-41047ae7ab58"
        | "4a1ac2d4-e5b1-4adc-8bd4-a3ac0a59b8b0"
        | "f35e8b32-1da2-4f5a-bc27-0b6d1fcfe10e"
        | "932159f9-95b2-4e76-a8dd-8849fe5c5dee" => "Табличные части",
        // dimensions and resources of registers
        "13134203-f60b-11d5-a3c7-0050bae0a776"
        | "b64d9a43-1642-11d6-a3c7-0050bae0a776"
        | "35b63b9d-0adf-4625-a047-10ae874c19a3"
        | "b12fc1e5-6c9a-4d1d-8c2c-cfeb5ff0b5b3" => "Измерения",
        "13134202-f60b-11d5-a3c7-0050bae0a776"
        | "b64d9a41-1642-11d6-a3c7-0050bae0a776"
        | "63405499-7491-4ce3-ac72-43433cbe4112"
        | "702b9ab6-fdb5-4e35-8b2e-7aa8b01b3f80" => "Ресурсы",
        // values of an enumeration
        "bee0a08c-07eb-40c0-8544-5c364c171465" => "Значения",
        // columns of a journal, fields of a constant… are rare: left out
        _ => return None,
    })
}

/// Columns of a tabular section.
const COLUMNS: &str = "888744e1-b616-11d4-9436-004095e12fc7";

/// The name at the head of a list: `{x,y,<uuid>},"Имя",{1,"ru","Синоним"},"Комментарий"`.
fn head(l: &[Node]) -> Option<Item> {
    for k in 0..l.len().saturating_sub(1) {
        let id = l[k].list();
        if id.len() == 3 && id[2].text().is_some_and(is_uuid) && id[0].text().is_some() {
            if let Node::Str(name) = &l[k + 1] {
                if name.is_empty() {
                    continue;
                }
                let synonym = l.get(k + 2).map(synonym).unwrap_or_default();
                let comment = match l.get(k + 3) {
                    Some(Node::Str(c)) => c.clone(),
                    _ => String::new(),
                };
                return Some(Item {
                    name: name.clone(),
                    synonym,
                    comment,
                    ..Item::default()
                });
            }
        }
    }
    None
}

/// `{1,"ru","Синоним"}` (or several languages): the Russian one, else the first.
fn synonym(n: &Node) -> String {
    let l = n.list();
    let pairs: Vec<(&str, &str)> = l
        .iter()
        .skip(1)
        .collect::<Vec<_>>()
        .chunks(2)
        .filter_map(|c| match c {
            [Node::Str(a), Node::Str(b)] => Some((a.as_str(), b.as_str())),
            _ => None,
        })
        .collect();
    pairs
        .iter()
        .find(|(lang, _)| *lang == "ru")
        .or(pairs.first())
        .map(|(_, s)| s.to_string())
        .unwrap_or_default()
}

/// The first name in a subtree, depth first.
fn first_head(n: &Node) -> Option<Item> {
    let l = n.list();
    head(l).or_else(|| l.iter().find_map(first_head))
}

/// The first `{"Pattern",…}` in a subtree.
fn first_pattern(n: &Node) -> Option<&[Node]> {
    let l = n.list();
    if matches!(l.first(), Some(Node::Str(s)) if s == "Pattern") {
        return Some(l);
    }
    l.iter().find_map(first_pattern)
}

/// The type in words: `{"Pattern",{"S",50},{"N",15,2,0}}` → «Строка(50), Число(15,2)».
pub fn type_text(p: &[Node], refs: &HashMap<String, String>) -> String {
    let parts: Vec<String> = p
        .iter()
        .skip(1)
        .filter_map(|t| {
            let l = t.list();
            let num = |k: usize| {
                l.get(k)
                    .and_then(Node::text)
                    .and_then(|x| x.parse::<u32>().ok())
            };
            Some(match l.first()?.text()? {
                "B" => "Булево".into(),
                "S" => match num(1) {
                    Some(0) | None => "Строка".into(),
                    Some(n) => format!("Строка({n})"),
                },
                "N" => match (num(1), num(2)) {
                    (Some(d), Some(0)) => format!("Число({d})"),
                    (Some(d), Some(f)) => format!("Число({d},{f})"),
                    _ => "Число".into(),
                },
                "D" => match l.get(1).and_then(Node::text) {
                    Some("D") => "Дата (дата)".into(),
                    Some("T") => "Дата (время)".into(),
                    _ => "Дата".into(),
                },
                "#" => {
                    let u = l.get(1)?.text()?;
                    refs.get(u)
                        .cloned()
                        .unwrap_or_else(|| std_type(u).unwrap_or("тип конфигурации").to_string())
                }
                "U" => return None,
                other => other.to_string(),
            })
        })
        .collect();
    parts.join(", ")
}

/// Types of the platform met in descriptions.
fn std_type(uuid: &str) -> Option<&'static str> {
    Some(match uuid {
        "e199ca70-93cf-46ce-a54b-6edc88c3a296" => "ХранилищеЗначения",
        "fc01b5df-97fe-449b-83d4-218a090e681e" => "УникальныйИдентификатор",
        "280f5f0e-9c8a-49cc-bf6d-4d296cc17a63" => "ОписаниеТипов",
        _ => return None,
    })
}

/// The list of defined types in the description of the configuration.
const DEFINED_TYPES: &str = "c045099e-13b9-4fb6-9d50-fca00202971e";

/// The reference type of an object of a class: «СправочникСсылка».
fn ref_prefix(class: &str) -> &'static str {
    match class {
        "Справочники" => "СправочникСсылка",
        "Документы" => "ДокументСсылка",
        "Перечисления" => "ПеречислениеСсылка",
        "ПланыВидовХарактеристик" => "ПланВидовХарактеристикСсылка",
        "ПланыСчетов" => "ПланСчетовСсылка",
        "ПланыВидовРасчета" => "ПланВидовРасчетаСсылка",
        "БизнесПроцессы" => "БизнесПроцессСсылка",
        "Задачи" => "ЗадачаСсылка",
        "ОпределяемыеТипы" => "ОпределяемыйТип",
        "ПланыОбмена" => "ПланОбменаСсылка",
        _ => "",
    }
}

/// Types of objects by their uuid: «СправочникСсылка.Валюты». The uuids of the types an object makes stand at
/// the head of its description: `{53,<uuid of a type>,…,{0,{1,{0,0,<uuid of the object>},"Валюты",…`.
pub fn type_names(
    db: &Db,
    table: &str,
    names: &HashMap<String, String>,
    p: &dyn Progress,
) -> Result<HashMap<String, String>> {
    let Some(root) = config::read_file(db, table, "root")? else {
        bail!("в {table} нет конфигурации")
    };
    let conf = brace::utf8_text(&root.inflated())
        .split(',')
        .map(|s| s.trim().to_string())
        .find(|s| is_uuid(s))
        .unwrap_or_default();
    let Some(conf_file) = config::read_file(db, table, &conf)? else {
        bail!("в {table} нет описания конфигурации")
    };
    let mut class_of: HashMap<String, &'static str> = HashMap::new();
    for (class, objs) in desc_lists(&conf_file) {
        // defined types are not a class with modules, but attributes use them as types
        let c = if class == DEFINED_TYPES {
            Some("ОпределяемыеТипы")
        } else {
            class_name(&class)
        };
        if let Some(c) = c {
            for o in objs {
                class_of.insert(o, c);
            }
        }
    }
    let descs = config::read_files_filtered(db, table, |n| class_of.contains_key(n), p)?;
    let mut out = HashMap::new();
    for d in &descs {
        let Some(&class) = class_of.get(&d.name) else {
            continue;
        };
        let prefix = ref_prefix(class);
        if prefix.is_empty() {
            continue;
        }
        let name = names
            .get(&d.name)
            .cloned()
            .unwrap_or_else(|| d.name.clone());
        let Ok(n) = brace::parse(&brace::utf8_text(&d.inflated())) else {
            continue;
        };
        // the types: the uuids right after the version at the head of the description
        let Some(top) = n.list().get(1) else { continue };
        for t in top
            .list()
            .iter()
            .skip(1)
            .map_while(Node::text)
            .filter(|t| is_uuid(t))
        {
            out.insert(t.to_string(), format!("{prefix}.{name}"));
        }
    }
    Ok(out)
}

fn items(list: &[Node], refs: &HashMap<String, String>) -> Vec<Item> {
    list.iter()
        .filter_map(|x| {
            let mut it = first_head(x)?;
            it.typ = first_pattern(x)
                .map(|p| type_text(p, refs))
                .unwrap_or_default();
            // columns of a tabular section: a list of its own inside the item
            let mut cols = Vec::new();
            find_lists(x, &mut |uuid, l| {
                if uuid == COLUMNS {
                    cols.extend(items(l, refs));
                }
            });
            if !cols.is_empty() {
                // a tabular section has no type of its own: the patterns inside are those of its columns
                it.typ.clear();
            }
            it.columns = cols;
            Some(it)
        })
        .collect()
}

/// Calls `f(uuid, items)` for each list `{uuid, count, item…}` whose items are lists.
fn find_lists(n: &Node, f: &mut dyn FnMut(&str, &[Node])) {
    let l = n.list();
    if l.len() >= 3 {
        if let (Some(a), Some(b)) = (l[0].text(), l[1].text()) {
            if is_uuid(a)
                && b.parse::<usize>().is_ok_and(|c| l.len() == c + 2)
                && l[2..].iter().all(|x| matches!(x, Node::List(_)))
            {
                f(a, &l[2..]);
                return;
            }
        }
    }
    for x in l {
        find_lists(x, f);
    }
}

/// Reads the description of an object (`file` — the name of its file in CONFIG).
pub fn read(db: &Db, table: &str, file: &str, refs: &HashMap<String, String>) -> Result<Object> {
    let Some(f) = config::read_file(db, table, file)? else {
        bail!("в {table} нет описания объекта {file}")
    };
    parse(&brace::utf8_text(&f.inflated()), refs)
}

pub fn parse(text: &str, refs: &HashMap<String, String>) -> Result<Object> {
    let n = brace::parse(text)?;
    let Some(me) = first_head(&n) else {
        bail!("в описании объекта нет имени")
    };
    let mut groups: Vec<Group> = Vec::new();
    find_lists(&n, &mut |uuid, l| {
        let Some(title) = group_title(uuid) else {
            return;
        };
        let v = items(l, refs);
        match groups.iter_mut().find(|g| g.title == title) {
            Some(g) => g.items.extend(v),
            None => groups.push(Group { title, items: v }),
        }
    });
    let order = [
        "Измерения",
        "Ресурсы",
        "Реквизиты",
        "Табличные части",
        "Значения",
    ];
    groups.sort_by_key(|g| order.iter().position(|t| *t == g.title));
    Ok(Object {
        name: me.name,
        synonym: me.synonym,
        comment: me.comment,
        groups,
    })
}

/// Attributes every object of a class has without being described: (name, type).
pub fn standard(class: &str) -> &'static [(&'static str, &'static str)] {
    match class {
        "Справочники" => &[
            ("Ссылка", "ссылка на этот справочник"),
            ("Код", "Строка или Число"),
            ("Наименование", "Строка"),
            ("Родитель", "ссылка на этот справочник"),
            ("Владелец", "ссылка на владельца"),
            ("ЭтоГруппа", "Булево"),
            ("ПометкаУдаления", "Булево"),
            ("Предопределенный", "Булево"),
            ("ИмяПредопределенныхДанных", "Строка"),
            ("ВерсияДанных", "Строка"),
        ],
        "Документы" => &[
            ("Ссылка", "ссылка на этот документ"),
            ("Номер", "Строка или Число"),
            ("Дата", "Дата"),
            ("Проведен", "Булево"),
            ("ПометкаУдаления", "Булево"),
            ("ВерсияДанных", "Строка"),
        ],
        "ПланыВидовХарактеристик" | "ПланыСчетов" | "ПланыВидовРасчета" => {
            &[
                ("Ссылка", "ссылка на этот план"),
                ("Код", "Строка"),
                ("Наименование", "Строка"),
                ("Родитель", "ссылка на этот план"),
                ("ПометкаУдаления", "Булево"),
                ("Предопределенный", "Булево"),
            ]
        }
        "РегистрыСведений" => &[
            ("Период", "Дата (если регистр периодический)"),
            (
                "Регистратор",
                "ссылка на документ (если подчинён регистратору)",
            ),
            ("НомерСтроки", "Число"),
            ("Активность", "Булево"),
        ],
        "РегистрыНакопления" | "РегистрыБухгалтерии" | "РегистрыРасчета" => {
            &[
                ("Период", "Дата"),
                ("Регистратор", "ссылка на документ"),
                ("НомерСтроки", "Число"),
                ("Активность", "Булево"),
                ("ВидДвижения", "Приход или Расход (у регистра остатков)"),
            ]
        }
        "ПланыОбмена" => &[
            ("Ссылка", "ссылка на этот план обмена"),
            ("Код", "Строка"),
            ("Наименование", "Строка"),
            ("НомерОтправленного", "Число"),
            ("НомерПринятого", "Число"),
            ("ПометкаУдаления", "Булево"),
        ],
        "Задачи" => &[
            ("Ссылка", "ссылка на эту задачу"),
            ("Номер", "Строка"),
            ("Дата", "Дата"),
            ("Наименование", "Строка"),
            ("Выполнена", "Булево"),
            ("БизнесПроцесс", "ссылка на бизнес-процесс"),
            ("ТочкаМаршрута", "точка маршрута"),
        ],
        "БизнесПроцессы" => &[
            ("Ссылка", "ссылка на этот бизнес-процесс"),
            ("Номер", "Строка"),
            ("Дата", "Дата"),
            ("Стартован", "Булево"),
            ("Завершен", "Булево"),
            ("ВедущаяЗадача", "ссылка на задачу"),
        ],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESC: &str = r##"{1,{53,aaaaaaaa-0000-0000-0000-000000000001,{0,{1,{0,0,7aadbb67-f93e-43bb-9f53-f14d2c2a347a},"Валюты",{1,"ru","Валюты"},"Список валют",0}}},
    {cf4abea7-37b2-11d4-940f-008048da11f9,2,
      {{3,{27,{2,{1,{0,0,9f67d228-79aa-44e6-8dc7-fae4fbdfef2a},"ЗагружаетсяИзИнтернета",{1,"ru","Загружается из Интернета"},"",0,0},{"Pattern",{"B"}}}}}},
      {{3,{27,{2,{1,{0,0,0e06dcab-3c49-4671-a2b3-39748621d08a},"Наценка",{0},"",0,0},{"Pattern",{"N",10,2,1},{"#",3a87ef2a-9de1-4d34-9e5f-3c8cdf53b3ab}}}}}}},
    {932159f9-95b2-4e76-a8dd-8849fe5c5ded,1,
      {{1,{0,0,11111111-0000-0000-0000-000000000000},"Курсы",{1,"ru","Курсы"},"",0},
        {888744e1-b616-11d4-9436-004095e12fc7,1,{{{0,0,22222222-0000-0000-0000-000000000000},"Курс",{0},"",{"Pattern",{"S",50,1}}}}}}}}"##;

    #[test]
    fn reads_attributes_sections_and_types() {
        let refs = HashMap::from([(
            "3a87ef2a-9de1-4d34-9e5f-3c8cdf53b3ab".to_string(),
            "СправочникСсылка.Валюты".to_string(),
        )]);
        let o = parse(DESC, &refs).unwrap();
        assert_eq!(o.name, "Валюты");
        assert_eq!(o.comment, "Список валют");
        assert_eq!(o.groups[0].title, "Реквизиты");
        let a = &o.groups[0].items;
        assert_eq!(a[0].name, "ЗагружаетсяИзИнтернета");
        assert_eq!(a[0].synonym, "Загружается из Интернета");
        assert_eq!(a[0].typ, "Булево");
        assert_eq!(a[1].typ, "Число(10,2), СправочникСсылка.Валюты");
        assert_eq!(o.groups[1].title, "Табличные части");
        let t = &o.groups[1].items[0];
        assert_eq!(t.name, "Курсы");
        assert_eq!(t.columns.len(), 1);
        assert_eq!(t.columns[0].name, "Курс");
        assert_eq!(t.columns[0].typ, "Строка(50)");
    }
}
