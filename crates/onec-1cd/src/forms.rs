//! The layout of a managed form, read from its description (`<uuid>.0` in CONFIG): groups, fields,
//! decorations, buttons and tables with their names and titles. It is enough to draw a sketch of the form;
//! sizes, fonts, visibility and conditional appearance are not read.
//!
//! An element of the form is a list whose second item is `{id,02023637-7868-4a5f-8576-835a76e0c9ba}`; the uuid
//! right before it in the parent list says what it is. Its name is the first string after the marker, the
//! number before the name is its kind, and the list right after the name holds the title: `{1,1,{"ru","Шапка"}}`.
//! Elements inside an element are its children. Checked on forms of 8.3 (wb_test).
use crate::brace::{self, Node};
use crate::config;
use crate::db::Db;
use crate::modules::Module;
use anyhow::{bail, Result};

const MARK: &str = "02023637-7868-4a5f-8576-835a76e0c9ba";
const GROUP: &str = "cd5394d0-7dda-4b56-8927-93ccbe967a01";
const FIELD: &str = "77ffcc29-7f2d-4223-b22f-19666e7250ba";
const DECORATION: &str = "3d3cb80c-508b-41fa-8a18-680cdf5f1712";
const BUTTON: &str = "a9f3b1ac-f51b-431e-b102-55a69acdecad";
const TABLE: &str = "143c00f7-a42d-4cd7-9189-88e4467dc768";

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// An ordinary group; `horizontal` lays its children in a row.
    Group {
        horizontal: bool,
    },
    /// Pages and one page of them.
    Pages,
    Page,
    /// The command bar of the form or of a table, a submenu, a group of buttons.
    CommandBar,
    Submenu,
    ButtonGroup,
    Input,
    Label,
    Check,
    Radio,
    Picture,
    /// A field of a kind not told apart: text document, chart, HTML…
    OtherField,
    Text,
    Image,
    Button,
    Hyperlink,
    Table,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Element {
    pub kind: Kind,
    pub name: String,
    /// The title set in the form; empty when the element takes it from data (then `caption` makes one).
    pub title: String,
    pub children: Vec<Element>,
}

impl Element {
    /// The title, or the name in words: «НаименованиеПолное» → «Наименование полное».
    pub fn caption(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        words(&self.name)
    }
}

/// «КурсВалютыВводитсяВручную» → «Курс валюты вводится вручную».
pub fn words(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase() || (p.is_uppercase() && next_lower) || p.is_ascii_digit()
            });
        if boundary {
            out.push(' ');
        }
        // a one-letter word between two words: «СвязанСКурсом» → «связан с курсом»
        let single = c.is_uppercase()
            && prev.is_some_and(|p| p.is_lowercase())
            && chars.get(i + 1).is_some_and(|n| n.is_uppercase())
            && chars.get(i + 2).is_some_and(|n| n.is_lowercase());
        if (boundary && next_lower) || single {
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Auxiliary elements every field and table has: menus, hints, search bars. They are not drawn.
fn auxiliary(name: &str) -> bool {
    [
        "ContextMenu",
        "КонтекстноеМеню",
        "ExtendedTooltip",
        "РасширеннаяПодсказка",
        "СтрокаПоиска",
        "СостояниеПросмотра",
        "УправлениеПоиском",
        "SearchString",
        "ViewStatus",
        "SearchControl",
    ]
    .iter()
    .any(|s| name.ends_with(s))
}

fn is_element(n: &Node) -> bool {
    let l = n.list();
    l.len() > 4
        && matches!(l.get(1), Some(Node::List(m)) if m.len() == 2 && m[1].text() == Some(MARK))
}

fn element(n: &Node, typ: Option<&str>) -> Element {
    let l = n.list();
    let at = l
        .iter()
        .enumerate()
        .skip(2)
        .take(10)
        .find(|(_, c)| matches!(c, Node::Str(_)))
        .map(|(i, _)| i);
    let name = at.and_then(|i| l[i].text()).unwrap_or("").to_string();
    let kind_no = at
        .and_then(|i| l.get(i - 1))
        .and_then(Node::text)
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(-1);
    let title = at
        .and_then(|i| l.get(i + 1))
        .map(title_of)
        .unwrap_or_default();
    let kind = match typ {
        Some(GROUP) => match kind_no {
            0 | 9 => Kind::CommandBar,
            1 => Kind::Submenu,
            3 => Kind::Pages,
            4 => Kind::Page,
            6 => Kind::ButtonGroup,
            _ => Kind::Group {
                horizontal: orientation(&l[at.map_or(0, |i| i + 1)..]),
            },
        },
        Some(FIELD) => match kind_no {
            1 => Kind::Label,
            2 => Kind::Input,
            3 => Kind::Check,
            4 => Kind::Picture,
            5 => Kind::Radio,
            _ => Kind::OtherField,
        },
        Some(DECORATION) => match kind_no {
            1 => Kind::Image,
            _ => Kind::Text,
        },
        Some(BUTTON) => match kind_no {
            2 => Kind::Hyperlink,
            _ => Kind::Button,
        },
        Some(TABLE) => Kind::Table,
        // the command bar of the form and of tables has no type before it
        _ if kind_no == 9 => Kind::CommandBar,
        _ => Kind::Unknown,
    };
    let mut children = Vec::new();
    let mut prev: Option<&str> = None;
    for c in l.iter().skip(2) {
        collect(c, prev, &mut children);
        prev = c.text().filter(|s| s.len() == 36);
    }
    Element {
        kind,
        name,
        title,
        children,
    }
}

/// `{1,1,{"ru","Шапка"}}` → «Шапка»: Russian first, else the first language.
fn title_of(n: &Node) -> String {
    let mut first = None;
    for c in n.list() {
        if let Node::List(p) = c {
            if let (Some(lang), Some(text)) = (
                p.first().and_then(Node::text),
                p.get(1).and_then(Node::text),
            ) {
                if lang == "ru" && !text.is_empty() {
                    return text.to_string();
                }
                if first.is_none() && !text.is_empty() {
                    first = Some(text.to_string());
                }
            }
        }
    }
    first.unwrap_or_default()
}

/// The properties of an ordinary group are the first long list after the name that is not an element:
/// `{28,1,…}`, its second item 0 = vertical, 1 or 2 = horizontal.
fn orientation(rest: &[Node]) -> bool {
    rest.iter()
        .find(|c| {
            !is_element(c)
                && c.list().len() > 15
                && c.list()[0].text().is_some_and(|s| s.parse::<u32>().is_ok())
        })
        .and_then(|p| p.list().get(1).and_then(Node::text))
        .is_some_and(|s| s == "1" || s == "2")
}

/// Elements found in `n` (not inside other elements), each with the type uuid that came before it.
fn collect(n: &Node, typ: Option<&str>, out: &mut Vec<Element>) {
    if is_element(n) {
        let e = element(n, typ);
        if !auxiliary(&e.name) {
            out.push(e);
        }
        return;
    }
    let mut prev: Option<&str> = None;
    for c in n.list() {
        collect(c, prev, out);
        prev = c.text().filter(|s| s.len() == 36);
    }
}

/// The elements of the form in a managed form description: the form command bar first, then the body.
pub fn parse(text: &str) -> Result<Vec<Element>> {
    let root = brace::parse(text)?;
    // `{N,{form…},"module",…}`: the form is item 1
    let Some(form) = root.list().get(1) else {
        bail!("это не описание управляемой формы")
    };
    let mut out = Vec::new();
    collect(form, None, &mut out);
    if out.is_empty() {
        bail!("в описании формы нет элементов");
    }
    Ok(out)
}

/// The layout of the form `m` (a module of kind «Форма …»).
pub fn layout(db: &Db, table: &str, m: &Module) -> Result<Vec<Element>> {
    if m.entry == crate::sources::FILE_ENTRY {
        anyhow::bail!("вид формы строится по базе .1CD; у исходников есть только модуль формы");
    }
    let Some(f) = config::read_file(db, table, &m.file)? else {
        bail!("нет файла {}", m.file)
    };
    let data = f.inflated();
    if data.starts_with(&[0xFF, 0xFF, 0xFF, 0x7F]) {
        bail!("обычная форма: её вид не читается, только модуль");
    }
    parse(&brace::utf8_text(&data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_split_names() {
        assert_eq!(words("НаименованиеПолное"), "Наименование полное");
        assert_eq!(
            words("КурсВалютыВводитсяВручную"),
            "Курс валюты вводится вручную"
        );
        assert_eq!(words("ИНН"), "ИНН");
        assert_eq!(words("ПолучитьИНН"), "Получить ИНН");
        assert_eq!(words("СвязанСКурсом"), "Связан с курсом");
    }

    #[test]
    fn reads_groups_fields_and_titles() {
        let m = MARK;
        let text = format!(
            "{{3,{{49,0,{{22,{{-1,{m}}},0,0,0,9,\"ФормаКоманднаяПанель\",{{1,0}}}},3,{GROUP},\
             {{22,{{150,{m}}},0,0,0,5,\"ГруппаШапка\",{{1,1,{{\"ru\",\"Шапка\"}}}},{{1,0}},\
             {{28,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0}},2,{FIELD},\
             {{34,{{4,{m}}},0,0,0,2,\"Код\",1,0,{{22,{{23,{m}}},0,0,0,8,\"КодКонтекстноеМеню\"}}}},\
             {FIELD},{{34,{{5,{m}}},0,0,0,3,\"ЭтоГруппа\",{{1,0}}}}}}}},\"Процедура А() КонецПроцедуры\"}}"
        );
        let els = parse(&text).unwrap();
        assert_eq!(els.len(), 2);
        assert_eq!(els[0].kind, Kind::CommandBar);
        let g = &els[1];
        assert_eq!(g.kind, Kind::Group { horizontal: true });
        assert_eq!(g.caption(), "Шапка");
        assert_eq!(g.children.len(), 2, "the context menu is left out");
        assert_eq!(g.children[0].kind, Kind::Input);
        assert_eq!(g.children[1].kind, Kind::Check);
        assert_eq!(g.children[1].caption(), "Это группа");
    }
}
