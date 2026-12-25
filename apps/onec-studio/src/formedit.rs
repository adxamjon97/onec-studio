//! The form editor, phase 2 (ED-5): what the form has besides its elements — attributes, commands, events —
//! and the edits that use them: a field from an attribute, a button from a command, a new command, an event with
//! its handler, the simple properties of an element by its kind. Works on the lines of Form.xml as `formxml` does.

use crate::formxml::{self, block_end, escape, indent_of, item_head, join, open_up, tabs, unescape, Node};

/// An attribute of the form (`<Attributes>`), or of the object the form edits (its path starts with `Объект.`).
#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    /// The path of the data: `Таймаут`, `Объект.Склад`.
    pub path: String,
    /// The first type: `xs:boolean`, `cfg:CatalogRef.Склады`…
    pub ty: String,
    pub main: bool,
    /// A table of rows: a tabular section of the object, a value table or tree of the form; its columns are the
    /// attributes whose path goes on from its path (`Объект.Товары.Цена`).
    pub table: bool,
}

impl Attr {
    pub fn boolean(&self) -> bool {
        self.ty == "xs:boolean"
    }
    /// The type in words, for the list.
    pub fn ty_words(&self) -> String {
        let t = self.ty.split_once(':').map(|x| x.1).unwrap_or(&self.ty);
        match t {
            "boolean" => "Булево".into(),
            "string" => "Строка".into(),
            "decimal" => "Число".into(),
            "dateTime" => "Дата".into(),
            "" => String::new(),
            "ValueTable" => "Таблица значений".into(),
            "ValueTree" => "Дерево значений".into(),
            "TabularSection" => "Табличная часть".into(),
            _ => t.replace("Ref.", " ").replace("Object.", " объект "),
        }
    }
}

/// A command of the form (`<Commands>`).
#[derive(Clone, Debug, PartialEq)]
pub struct Cmd {
    pub name: String,
    pub id: i64,
    pub title: String,
    pub action: String,
}

/// The lines of the section `tag` (`<Attributes>`, `<Commands>`) one tab under `<Form>`: (start, end).
fn section(lines: &[&str], tag: &str) -> Option<(usize, usize)> {
    let open = format!("<{tag}>");
    let s = (0..lines.len()).find(|&i| indent_of(lines[i]) == 1 && lines[i].trim() == open)?;
    Some((s, block_end(lines, s, tag, 1)))
}

/// The direct items of a section: (start, end, name, id) of `<X name=… id=…>` at two tabs.
fn section_items(lines: &[&str], tag: &str) -> Vec<(usize, usize, String, i64)> {
    let Some((s, e)) = section(lines, tag) else { return vec![] };
    let mut out = Vec::new();
    let mut i = s + 1;
    while i < e {
        if indent_of(lines[i]) == 2 {
            if let Some((t, name, id, closed)) = item_head(lines[i]) {
                let end = if closed { i } else { block_end(lines, i, &t, 2) };
                out.push((i, end, name, id));
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// A one-line property `<tag>value</tag>` at `indent` between two lines.
fn prop_in(lines: &[&str], from: usize, to: usize, indent: usize, tag: &str) -> Option<String> {
    let (o, c) = (format!("<{tag}>"), format!("</{tag}>"));
    (from..to).find_map(|i| {
        let l = lines[i];
        (indent_of(l) == indent).then(|| l.trim().strip_prefix(o.as_str()).and_then(|x| x.strip_suffix(c.as_str())).map(unescape)).flatten()
    })
}

fn content_in(lines: &[&str], from: usize, to: usize) -> String {
    (from..to).find_map(|k| lines[k].trim().strip_prefix("<v8:content>").and_then(|x| x.strip_suffix("</v8:content>"))).map(unescape).unwrap_or_default()
}

fn first_type(lines: &[&str], from: usize, to: usize) -> String {
    (from..to).find_map(|i| lines[i].trim().strip_prefix("<v8:Type>").and_then(|x| x.strip_suffix("</v8:Type>")).map(String::from)).unwrap_or_default()
}

/// The attributes of the form; a value table or tree is followed by its columns (`Таблица.Колонка`).
pub fn attributes(text: &str) -> Vec<Attr> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    for (s, e, name, _) in section_items(&lines, "Attributes") {
        let ty = first_type(&lines, s, e);
        let main = prop_in(&lines, s, e, 3, "MainAttribute").as_deref() == Some("true");
        let table = matches!(ty.as_str(), "v8:ValueTable" | "v8:ValueTree");
        // the columns: <Columns> at three tabs, <Column name=…> at four
        let mut cols = Vec::new();
        if table {
            let mut i = s + 1;
            while i < e {
                if indent_of(lines[i]) == 4 {
                    if let Some((t, col, _, closed)) = item_head(lines[i]) {
                        let end = if closed { i } else { block_end(&lines, i, &t, 4) };
                        if t == "Column" {
                            cols.push(Attr { path: format!("{name}.{col}"), ty: first_type(&lines, i, end), main: false, table: false });
                        }
                        i = end + 1;
                        continue;
                    }
                }
                i += 1;
            }
        }
        out.push(Attr { path: name, ty, main, table });
        out.extend(cols);
    }
    out
}

/// The columns of the table at `path` among `attrs`: the attributes one step under it.
pub fn columns_of<'a>(attrs: &'a [Attr], path: &str) -> Vec<&'a Attr> {
    attrs.iter().filter(|a| a.path.strip_prefix(path).and_then(|r| r.strip_prefix('.')).is_some_and(|r| !r.contains('.'))).collect()
}

/// The table the column at `path` belongs to: `Объект.Товары` of `Объект.Товары.Цена`, if `attrs` has it.
pub fn table_of<'a>(attrs: &'a [Attr], path: &str) -> Option<&'a Attr> {
    let (parent, _) = path.rsplit_once('.')?;
    attrs.iter().find(|a| a.table && a.path == parent)
}

pub fn commands(text: &str) -> Vec<Cmd> {
    let lines: Vec<&str> = text.split('\n').collect();
    section_items(&lines, "Commands")
        .into_iter()
        .map(|(s, e, name, id)| Cmd { title: content_in(&lines, s, e), action: prop_in(&lines, s, e, 3, "Action").unwrap_or_default(), name, id })
        .collect()
}

/// The attributes of the object of an object's XML (`Catalogs/X.xml`): as `Объект.<Имя>` with their types; a
/// tabular section as `Объект.<Секция>` (a table) followed by its attributes `Объект.<Секция>.<Имя>`.
pub fn object_attributes(object_xml: &str) -> Vec<Attr> {
    let lines: Vec<&str> = object_xml.split('\n').collect();
    let mut out = Vec::new();
    // the tabular section being read: its name and its last line
    let mut section: Option<(String, usize)> = None;
    for i in 0..lines.len() {
        if section.as_ref().is_some_and(|s| i > s.1) {
            section = None;
        }
        let t = lines[i].trim_start();
        let tag = if t.starts_with("<Attribute uuid=") {
            "Attribute"
        } else if t.starts_with("<TabularSection uuid=") {
            "TabularSection"
        } else {
            continue;
        };
        if t.ends_with("/>") {
            continue;
        }
        let d = indent_of(lines[i]);
        let e = block_end(&lines, i, tag, d);
        // the name is in the element's own <Properties>, not in those of its children
        let props_end = (i + 1..e).find(|&k| indent_of(lines[k]) == d + 1 && lines[k].trim() == "</Properties>").unwrap_or(e);
        let name = prop_in(&lines, i, props_end, d + 2, "Name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        if tag == "TabularSection" {
            out.push(Attr { path: format!("Объект.{name}"), ty: "TabularSection".into(), main: false, table: true });
            section = Some((name, e));
            continue;
        }
        let ty = first_type(&lines, i, e);
        let path = match &section {
            Some((s, _)) => format!("Объект.{s}.{name}"),
            None => format!("Объект.{name}"),
        };
        out.push(Attr { path, ty, main: false, table: false });
    }
    out
}

/// The attributes of an object of an EDT project (its `.mdo`, read by `typing::mdo_meta`), as `object_attributes`.
pub fn mdo_attributes(m: &crate::querybuild::ObjectMeta) -> Vec<Attr> {
    // the types come in words: a boolean is told by them
    let attr = |path: String, ty: &str| Attr { path, ty: if ty == "Булево" { "xs:boolean".into() } else { ty.to_string() }, main: false, table: false };
    let mut out: Vec<Attr> = m.attributes.iter().map(|f| attr(format!("Объект.{}", f.name), &f.ty)).collect();
    for (s, fields) in &m.sections {
        out.push(Attr { path: format!("Объект.{s}"), ty: "TabularSection".into(), main: false, table: true });
        out.extend(fields.iter().map(|f| attr(format!("Объект.{s}.{}", f.name), &f.ty)));
    }
    out
}

/// The data paths the elements of the form already show.
pub fn used_paths(text: &str) -> Vec<String> {
    text.split('\n').filter_map(|l| l.trim().strip_prefix("<DataPath>").and_then(|x| x.strip_suffix("</DataPath>")).map(unescape)).collect()
}

/// The commands the buttons of the form already call (`Form.Command.X` → `X`).
pub fn used_commands(text: &str) -> Vec<String> {
    text.split('\n').filter_map(|l| l.trim().strip_prefix("<CommandName>Form.Command.").and_then(|x| x.strip_suffix("</CommandName>")).map(String::from)).collect()
}

/// A name no element of the form has (attributes and commands have names of their own).
fn free_name(text: &str, base: &str) -> String {
    let end = text.find("\n\t<Attributes>").or_else(|| text.find("\n\t<Commands>")).unwrap_or(text.len());
    let items = &text[..end];
    let taken = |n: &str| items.contains(&format!("name=\"{n}\""));
    if !taken(base) {
        return base.to_string();
    }
    (1..).map(|k| format!("{base}{k}")).find(|n| !taken(n)).unwrap()
}

/// Where a new element goes and its indent: after `after`, or at the end of the form's elements.
fn place(text: &str, lines: &mut Vec<String>, after: Option<&str>) -> Option<(usize, usize)> {
    let f = formxml::parse(text);
    if let Some(n) = after.and_then(|a| f.find(a)) {
        // after a column: after its table (only columns go into a table)
        let host = f.flat().into_iter().map(|(_, t)| t).filter(|t| t.tag == "Table" && t.start < n.start && t.end > n.end).min_by_key(|t| t.end - t.start);
        let n = host.unwrap_or(n);
        return Some((n.end + 1, n.indent));
    }
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    if let Some(s) = (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && refs[i].trim() == "<ChildItems>") {
        return Some((block_end(&refs, s, "ChildItems", 1), 2));
    }
    let before = (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && matches!(refs[i].trim(), "<Attributes>" | "<Attributes/>" | "<Commands>" | "</Form>"))?;
    lines.insert(before, "\t<ChildItems>".into());
    lines.insert(before + 1, "\t</ChildItems>".into());
    Some((before + 1, 2))
}

fn insert(lines: &mut Vec<String>, at: usize, block: Vec<String>) {
    for (k, l) in block.into_iter().enumerate() {
        lines.insert(at + k, l);
    }
}

/// The table of the form that shows the rows at `rows` (its `DataPath`).
pub fn table_showing(text: &str, rows: &str) -> Option<Node> {
    let lines: Vec<&str> = text.split('\n').collect();
    let f = formxml::parse(text);
    f.flat().into_iter().map(|(_, n)| n).find(|n| n.tag == "Table" && prop_in(&lines, n.start + 1, n.end, n.indent + 1, "DataPath").as_deref() == Some(rows)).cloned()
}

/// Where a column of table `t` goes: after `after` if it is in the table, else at the end of the table's
/// `<ChildItems>` (made if the table has none).
fn place_in_table(lines: &mut Vec<String>, f: &formxml::Form, t: &Node, after: Option<&str>) -> (usize, usize) {
    if let Some(n) = after.and_then(|a| f.find(a)).filter(|n| n.start > t.start && n.end < t.end && n.indent == t.indent + 2) {
        return (n.end + 1, n.indent);
    }
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    if let Some(s) = (t.start + 1..t.end).find(|&i| indent_of(refs[i]) == t.indent + 1 && refs[i].trim() == "<ChildItems>") {
        return (block_end(&refs, s, "ChildItems", t.indent + 1), t.indent + 2);
    }
    lines.insert(t.end, format!("{}<ChildItems>", tabs(t.indent + 1)));
    lines.insert(t.end + 1, format!("{}</ChildItems>", tabs(t.indent + 1)));
    (t.end + 1, t.indent + 2)
}

/// A field for the attribute at `path`: a check box for a boolean, an input field otherwise. A column of a table
/// (`Объект.Товары.Цена`) goes into the table that shows its rows, named as 1C names it (`ТоварыЦена`).
/// (text, its name)
pub fn add_field(text: &str, after: Option<&str>, path: &str, boolean: bool) -> Option<(String, String)> {
    let f = formxml::parse(text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let table = path.rsplit_once('.').and_then(|(rows, _)| table_showing(text, rows));
    let (at, d) = match &table {
        Some(t) => place_in_table(&mut lines, &f, t, after),
        None => place(text, &mut lines, after)?,
    };
    let last = path.rsplit('.').next().unwrap_or(path);
    let name = free_name(text, &match &table {
        Some(t) => format!("{}{last}", t.name),
        None => last.to_string(),
    });
    let mut id = f.max_id;
    let mut next = || {
        id += 1;
        id
    };
    let tag = if boolean { "CheckBoxField" } else { "InputField" };
    let t = |k: usize| tabs(d + k);
    let mut block = vec![format!("{}<{tag} name=\"{}\" id=\"{}\">", t(0), escape(&name), next()), format!("{}<DataPath>{}</DataPath>", t(1), escape(path))];
    if boolean {
        block.push(format!("{}<CheckBoxType>Auto</CheckBoxType>", t(1)));
    }
    block.push(format!("{}<ContextMenu name=\"{}КонтекстноеМеню\" id=\"{}\"/>", t(1), escape(&name), next()));
    block.push(format!("{}<ExtendedTooltip name=\"{}РасширеннаяПодсказка\" id=\"{}\"/>", t(1), escape(&name), next()));
    block.push(format!("{}</{tag}>", t(0)));
    insert(&mut lines, at, block);
    Some((join(lines), name))
}

/// A table for the rows at `path` (a tabular section `Объект.Товары`, a value table of the form) with a column for
/// each of `columns` (path, boolean). (text, its name)
pub fn add_table(text: &str, after: Option<&str>, path: &str, columns: &[(String, bool)]) -> Option<(String, String)> {
    let f = formxml::parse(text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let (at, d) = place(text, &mut lines, after)?;
    let name = free_name(text, path.rsplit('.').next().unwrap_or(path));
    let mut id = f.max_id;
    let mut next = || {
        id += 1;
        id
    };
    let t = |k: usize| tabs(d + k);
    let n = escape(&name);
    let mut block = vec![
        format!("{}<Table name=\"{n}\" id=\"{}\">", t(0), next()),
        format!("{}<DataPath>{}</DataPath>", t(1), escape(path)),
        format!("{}<RowFilter xsi:nil=\"true\"/>", t(1)),
        format!("{}<ContextMenu name=\"{n}КонтекстноеМеню\" id=\"{}\"/>", t(1), next()),
        format!("{}<AutoCommandBar name=\"{n}КоманднаяПанель\" id=\"{}\"/>", t(1), next()),
        format!("{}<ExtendedTooltip name=\"{n}РасширеннаяПодсказка\" id=\"{}\"/>", t(1), next()),
    ];
    // the additions 1C makes for every table: search string, view status, search control
    for (tag, suffix, ty) in [("SearchStringAddition", "СтрокаПоиска", "SearchStringRepresentation"), ("ViewStatusAddition", "СостояниеПросмотра", "ViewStatusRepresentation"), ("SearchControlAddition", "УправлениеПоиском", "SearchControl")] {
        block.push(format!("{}<{tag} name=\"{n}{suffix}\" id=\"{}\">", t(1), next()));
        block.push(format!("{}<AdditionSource>", t(2)));
        block.push(format!("{}<Item>{n}</Item>", t(3)));
        block.push(format!("{}<Type>{ty}</Type>", t(3)));
        block.push(format!("{}</AdditionSource>", t(2)));
        block.push(format!("{}<ContextMenu name=\"{n}{suffix}КонтекстноеМеню\" id=\"{}\"/>", t(2), next()));
        block.push(format!("{}<ExtendedTooltip name=\"{n}{suffix}РасширеннаяПодсказка\" id=\"{}\"/>", t(2), next()));
        block.push(format!("{}</{tag}>", t(1)));
    }
    if !columns.is_empty() {
        block.push(format!("{}<ChildItems>", t(1)));
        for (col, boolean) in columns {
            let c = escape(&format!("{name}{}", col.rsplit('.').next().unwrap_or(col)));
            let tag = if *boolean { "CheckBoxField" } else { "InputField" };
            block.push(format!("{}<{tag} name=\"{c}\" id=\"{}\">", t(2), next()));
            block.push(format!("{}<DataPath>{}</DataPath>", t(3), escape(col)));
            if *boolean {
                block.push(format!("{}<EditMode>EnterOnInput</EditMode>", t(3)));
                block.push(format!("{}<CheckBoxType>Auto</CheckBoxType>", t(3)));
            }
            block.push(format!("{}<ContextMenu name=\"{c}КонтекстноеМеню\" id=\"{}\"/>", t(3), next()));
            block.push(format!("{}<ExtendedTooltip name=\"{c}РасширеннаяПодсказка\" id=\"{}\"/>", t(3), next()));
            block.push(format!("{}</{tag}>", t(2)));
        }
        block.push(format!("{}</ChildItems>", t(1)));
    }
    block.push(format!("{}</Table>", t(0)));
    insert(&mut lines, at, block);
    Some((join(lines), name))
}

/// A button that calls the form's command `command`. (text, its name)
pub fn add_button(text: &str, after: Option<&str>, command: &str) -> Option<(String, String)> {
    let f = formxml::parse(text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let (at, d) = place(text, &mut lines, after)?;
    let name = free_name(text, &format!("Кнопка{command}"));
    let t = |k: usize| tabs(d + k);
    let block = vec![
        format!("{}<Button name=\"{}\" id=\"{}\">", t(0), escape(&name), f.max_id + 1),
        format!("{}<Type>UsualButton</Type>", t(1)),
        format!("{}<CommandName>Form.Command.{}</CommandName>", t(1), escape(command)),
        format!("{}<ExtendedTooltip name=\"{}РасширеннаяПодсказка\" id=\"{}\"/>", t(1), escape(&name), f.max_id + 2),
        format!("{}</Button>", t(0)),
    ];
    insert(&mut lines, at, block);
    Some((join(lines), name))
}

/// A new command of the form; its action is a procedure of the same name. None: the name is taken.
pub fn add_command(text: &str, name: &str, title: &str) -> Option<String> {
    if name.is_empty() || commands(text).iter().any(|c| c.name == name) {
        return None;
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let refs: Vec<&str> = text.split('\n').collect();
    let id = commands(text).iter().map(|c| c.id).max().unwrap_or(0) + 1;
    let at = match section(&refs, "Commands") {
        Some((_, e)) => e,
        None => {
            let end = (0..refs.len()).rev().find(|&i| refs[i].trim() == "</Form>")?;
            // after the attributes and their parameters, before </Form>
            lines.insert(end, "\t<Commands>".into());
            lines.insert(end + 1, "\t</Commands>".into());
            end + 1
        }
    };
    let mut block = vec![format!("\t\t<Command name=\"{}\" id=\"{id}\">", escape(name))];
    if !title.is_empty() {
        block.extend(["\t\t\t<Title>".into(), "\t\t\t\t<v8:item>".into(), "\t\t\t\t\t<v8:lang>ru</v8:lang>".into(), format!("\t\t\t\t\t<v8:content>{}</v8:content>", escape(title)), "\t\t\t\t</v8:item>".into(), "\t\t\t</Title>".into()]);
    }
    block.push(format!("\t\t\t<Action>{}</Action>", escape(name)));
    block.push("\t\t</Command>".into());
    insert(&mut lines, at, block);
    Some(join(lines))
}

/// The `<Events>` of an element (or of the form, `None`): its lines, the indent of the events.
fn events_block(lines: &[&str], el: Option<&Node>) -> (Option<(usize, usize)>, usize) {
    let (from, to, d) = match el {
        Some(n) => (n.start + 1, n.end, n.indent + 1),
        None => (0, lines.len(), 1),
    };
    let found = (from..to).find(|&i| indent_of(lines[i]) == d && lines[i].trim() == "<Events>").map(|s| (s, block_end(lines, s, "Events", d)));
    (found, d)
}

/// The events of an element (or of the form): (event, handler).
pub fn events(text: &str, element: Option<&str>) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let f = formxml::parse(text);
    let el = element.and_then(|n| f.find(n));
    if element.is_some() && el.is_none() {
        return vec![];
    }
    let (Some((s, e)), _) = events_block(&lines, el) else { return vec![] };
    (s + 1..e)
        .filter_map(|i| {
            let t = lines[i].trim().strip_prefix("<Event name=\"")?;
            let (ev, rest) = t.split_once('"')?;
            let h = rest.strip_prefix('>')?.strip_suffix("</Event>")?;
            Some((ev.to_string(), unescape(h)))
        })
        .collect()
}

/// Sets the handler of `event` of an element (or of the form), or removes it (`None`).
pub fn set_event(text: &str, element: Option<&str>, event: &str, handler: Option<&str>) -> Option<String> {
    let f = formxml::parse(text);
    let mut el = match element {
        Some(n) => Some(f.find(n)?.clone()),
        None => None,
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if let Some(n) = el.as_mut() {
        open_up(&mut lines, n);
    }
    let refs: Vec<String> = lines.clone();
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    let (block, d) = events_block(&refs, el.as_ref());
    let line = handler.map(|h| format!("{}<Event name=\"{event}\">{}</Event>", tabs(d + 1), escape(h)));
    let prefix = format!("<Event name=\"{event}\">");
    match block {
        Some((s, e)) => {
            match (s + 1..e).find(|&i| refs[i].trim().starts_with(&prefix)) {
                Some(i) => match line {
                    Some(l) => lines[i] = l,
                    None => {
                        lines.remove(i);
                        if e - s == 2 {
                            lines.drain(s..s + 2);
                        }
                    }
                },
                None => {
                    if let Some(l) = line {
                        lines.insert(e, l);
                    }
                }
            }
        }
        None => {
            let Some(l) = line else { return Some(text.to_string()) };
            // the form's events: after its command bar; an element's: before its children, or last
            let at = match el.as_ref() {
                None => {
                    let bar = (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && refs[i].trim_start().starts_with("<AutoCommandBar "));
                    match bar {
                        Some(b) => {
                            let t = formxml::parse(text).command_bar.map(|c| c.end).unwrap_or(b);
                            t + 1
                        }
                        None => (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && refs[i].trim() == "<ChildItems>")?,
                    }
                }
                Some(n) => (n.start + 1..n.end).find(|&i| indent_of(refs[i]) == d && refs[i].trim() == "<ChildItems>").unwrap_or(n.end),
            };
            insert(&mut lines, at, vec![format!("{}<Events>", tabs(d)), l, format!("{}</Events>", tabs(d))]);
        }
    }
    Some(join(lines))
}

/// How a property is edited.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    Bool,
    Number,
    Text,
    Choice(&'static [&'static str]),
}

/// The simple properties the window offers for an element by its tag: (tag, title, kind).
pub fn kind_props(tag: &str) -> &'static [(&'static str, &'static str, PropKind)] {
    use PropKind::*;
    const TITLE_LOC: &[&str] = &["Auto", "None", "Left", "Top", "Right", "Bottom"];
    match tag {
        "InputField" => &[
            ("ReadOnly", "Только просмотр", Bool),
            ("TitleLocation", "Положение заголовка", Choice(TITLE_LOC)),
            ("Width", "Ширина", Number),
            ("Height", "Высота", Number),
            ("HorizontalStretch", "Растягивать по ширине", Bool),
            ("MultiLine", "Многострочный", Bool),
            ("PasswordMode", "Режим пароля", Bool),
            ("ChoiceButton", "Кнопка выбора", Bool),
            ("ClearButton", "Кнопка очистки", Bool),
            ("AutoMarkIncomplete", "Автоотметка незаполненного", Bool),
        ],
        "CheckBoxField" => &[
            ("ReadOnly", "Только просмотр", Bool),
            ("TitleLocation", "Положение заголовка", Choice(TITLE_LOC)),
            ("CheckBoxType", "Вид флажка", Choice(&["Auto", "CheckBox", "Switcher", "Tumbler"])),
        ],
        "LabelField" => &[("TitleLocation", "Положение заголовка", Choice(TITLE_LOC)), ("Width", "Ширина", Number), ("Hiperlink", "Гиперссылка", Bool)],
        "UsualGroup" => &[
            ("Group", "Группировка", Choice(&["Vertical", "Horizontal", "AlwaysHorizontal", "HorizontalIfPossible"])),
            ("Representation", "Отображение", Choice(&["None", "NormalSeparation", "WeakSeparation", "StrongSeparation"])),
            ("ShowTitle", "Показывать заголовок", Bool),
            ("Behavior", "Поведение", Choice(&["Usual", "Collapsible", "PopUp"])),
            ("HorizontalStretch", "Растягивать по ширине", Bool),
        ],
        "Pages" => &[("PagesRepresentation", "Отображение страниц", Choice(&["None", "TabsOnTop", "TabsOnBottom", "TabsOnLeft", "TabsOnRight"]))],
        "Page" => &[("Group", "Группировка", Choice(&["Vertical", "Horizontal", "AlwaysHorizontal", "HorizontalIfPossible"]))],
        "Button" => &[
            ("Type", "Вид", Choice(&["UsualButton", "Hyperlink", "CommandBarButton"])),
            ("DefaultButton", "Кнопка по умолчанию", Bool),
            ("Representation", "Отображение", Choice(&["Auto", "Text", "Picture", "PictureAndText"])),
            ("Width", "Ширина", Number),
        ],
        "LabelDecoration" => &[("Hyperlink", "Гиперссылка", Bool), ("Width", "Ширина", Number), ("HorizontalStretch", "Растягивать по ширине", Bool)],
        "Table" => &[
            ("ReadOnly", "Только просмотр", Bool),
            ("Representation", "Отображение", Choice(&["List", "Tree", "HierarchicalList"])),
            ("HeightInTableRows", "Высота в строках", Number),
            ("ChangeRowSet", "Изменять состав строк", Bool),
            ("ChangeRowOrder", "Изменять порядок строк", Bool),
        ],
        _ => &[],
    }
}

/// The value of property `tag` of element `name` (one line `<tag>v</tag>`).
pub fn prop(text: &str, name: &str, tag: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let n = formxml::parse(text).find(name)?.clone();
    prop_in(&lines, n.start + 1, n.end, n.indent + 1, tag)
}

/// The lines that come after the simple properties of an element: a new property goes before the first of them.
const AFTER_PROPS: &[&str] = &["<ContextMenu", "<ExtendedTooltip", "<AutoCommandBar", "<SearchStringAddition", "<ViewStatusAddition", "<SearchControlAddition", "<Events>", "<ChildItems>"];

/// Sets property `tag` of element `name` to `value`, or removes it (`None`).
pub fn set_prop(text: &str, name: &str, tag: &str, value: Option<&str>) -> Option<String> {
    let mut n = formxml::parse(text).find(name)?.clone();
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let (o, c) = (format!("<{tag}>"), format!("</{tag}>"));
    let d = n.indent + 1;
    let old = (n.start + 1..n.end).find(|&i| indent_of(&lines[i]) == d && lines[i].trim().starts_with(&o) && lines[i].trim().ends_with(&c));
    let line = value.map(|v| format!("{}{o}{}{c}", tabs(d), escape(v)));
    match (old, line) {
        (Some(i), Some(l)) => lines[i] = l,
        (Some(i), None) => {
            lines.remove(i);
        }
        (None, Some(l)) => {
            open_up(&mut lines, &mut n);
            let at = (n.start + 1..n.end).find(|&i| indent_of(&lines[i]) == d && AFTER_PROPS.iter().any(|p| lines[i].trim_start().starts_with(p))).unwrap_or(n.end);
            lines.insert(at, l);
        }
        (None, None) => {}
    }
    Some(join(lines))
}

/// The events the window offers for an element by its tag (or for the form): (event, title, parameters, server).
pub fn kind_events(tag: Option<&str>) -> &'static [(&'static str, &'static str, &'static str)] {
    match tag {
        None => &[
            ("OnCreateAtServer", "При создании на сервере", "Отказ, СтандартнаяОбработка"),
            ("OnOpen", "При открытии", "Отказ"),
            ("BeforeClose", "Перед закрытием", "Отказ, ЗавершениеРаботы, ТекстПредупреждения, СтандартнаяОбработка"),
            ("OnClose", "При закрытии", "ЗавершениеРаботы"),
            ("NotificationProcessing", "Обработка оповещения", "ИмяСобытия, Параметр, Источник"),
            ("ChoiceProcessing", "Обработка выбора", "ВыбранноеЗначение, ИсточникВыбора"),
            ("BeforeWriteAtServer", "Перед записью на сервере", "Отказ, ТекущийОбъект, ПараметрыЗаписи"),
            ("OnReadAtServer", "При чтении на сервере", "ТекущийОбъект"),
        ],
        Some("InputField") => &[
            ("OnChange", "При изменении", "Элемент"),
            ("StartChoice", "Начало выбора", "Элемент, ДанныеВыбора, СтандартнаяОбработка"),
            ("Clearing", "Очистка", "Элемент, СтандартнаяОбработка"),
            ("ChoiceProcessing", "Обработка выбора", "Элемент, ВыбранноеЗначение, СтандартнаяОбработка"),
            ("AutoComplete", "Автоподбор", "Элемент, Текст, ДанныеВыбора, ПараметрыПолученияДанных, Ожидание, СтандартнаяОбработка"),
        ],
        Some("CheckBoxField" | "RadioButtonField") => &[("OnChange", "При изменении", "Элемент")],
        Some("LabelField" | "LabelDecoration" | "PictureDecoration" | "PictureField") => &[("Click", "Нажатие", "Элемент")],
        Some("Table") => &[
            ("Selection", "Выбор", "Элемент, ВыбраннаяСтрока, Поле, СтандартнаяОбработка"),
            ("OnActivateRow", "При активизации строки", "Элемент"),
            ("BeforeAddRow", "Перед началом добавления", "Элемент, Отказ, Копирование, Родитель, Группа, Параметр"),
            ("BeforeDeleteRow", "Перед удалением", "Элемент, Отказ"),
            ("OnChange", "При изменении", "Элемент"),
        ],
        Some("Pages") => &[("OnCurrentPageChange", "При смене страницы", "Элемент, ТекущаяСтраница")],
        _ => &[],
    }
}

/// The name a new handler gets: the element's name and the event's title without spaces (`КомандаПриИзменении`),
/// for the form the title alone (`ПриОткрытии`).
pub fn handler_name(element: Option<&str>, title: &str) -> String {
    let t: String = title.split_whitespace().map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect();
    format!("{}{t}", element.unwrap_or(""))
}

/// The procedure of a handler for the module: on the server for the form's events «…НаСервере», on the client else.
pub fn handler_stub(name: &str, params: &str, server: bool) -> String {
    format!("\n{}\nПроцедура {name}({params})\n\t\nКонецПроцедуры\n", if server { "&НаСервере" } else { "&НаКлиенте" })
}

/// Whether the module has the procedure (or function) `name`, and its line.
pub fn procedure_line(module: &str, name: &str) -> Option<usize> {
    let low = name.to_lowercase();
    module.split('\n').position(|l| {
        let t = l.trim_start().to_lowercase();
        ["процедура ", "функция ", "procedure ", "function "].iter().any(|k| t.strip_prefix(k).is_some_and(|r| r.trim_start().starts_with(&low) && r.trim_start()[low.len()..].trim_start().starts_with('(')))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: &str = "<?xml version=\"1.0\"?>\n<Form xmlns=\"x\" version=\"2.18\">\n\t<AutoCommandBar name=\"ФормаКоманднаяПанель\" id=\"-1\"/>\n\t<ChildItems>\n\t\t<InputField name=\"Склад\" id=\"1\">\n\t\t\t<DataPath>Склад</DataPath>\n\t\t\t<ContextMenu name=\"СкладКМ\" id=\"2\"/>\n\t\t\t<ExtendedTooltip name=\"СкладРП\" id=\"3\"/>\n\t\t</InputField>\n\t</ChildItems>\n\t<Attributes>\n\t\t<Attribute name=\"Объект\" id=\"1\">\n\t\t\t<Type>\n\t\t\t\t<v8:Type>cfg:DataProcessorObject.Склад</v8:Type>\n\t\t\t</Type>\n\t\t\t<MainAttribute>true</MainAttribute>\n\t\t</Attribute>\n\t\t<Attribute name=\"Склад\" id=\"2\">\n\t\t\t<Type>\n\t\t\t\t<v8:Type>cfg:CatalogRef.Склады</v8:Type>\n\t\t\t</Type>\n\t\t</Attribute>\n\t\t<Attribute name=\"Подробно\" id=\"3\">\n\t\t\t<Type>\n\t\t\t\t<v8:Type>xs:boolean</v8:Type>\n\t\t\t</Type>\n\t\t</Attribute>\n\t</Attributes>\n</Form>";

    #[test]
    fn reads_attributes_commands_and_paths() {
        let a = attributes(F);
        assert_eq!(a.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), ["Объект", "Склад", "Подробно"]);
        assert!(a[0].main && a[2].boolean() && !a[1].boolean());
        assert_eq!(a[1].ty_words(), "Catalog Склады");
        assert_eq!(used_paths(F), ["Склад"]);
        assert!(commands(F).is_empty());
        let o = object_attributes("<MetaDataObject>\n\t<DataProcessor uuid=\"u\">\n\t\t<ChildObjects>\n\t\t\t<Attribute uuid=\"a\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Каталог</Name>\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>xs:string</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Properties>\n\t\t\t</Attribute>\n\t\t</ChildObjects>\n\t</DataProcessor>\n</MetaDataObject>");
        assert_eq!(o, [Attr { path: "Объект.Каталог".into(), ty: "xs:string".into(), main: false, table: false }]);
    }

    #[test]
    fn adds_fields_buttons_and_commands() {
        let (t, n) = add_field(F, Some("Склад"), "Подробно", true).unwrap();
        assert_eq!(n, "Подробно");
        let f = formxml::parse(&t);
        let el = f.find("Подробно").unwrap();
        assert_eq!((el.tag.as_str(), el.id), ("CheckBoxField", 4));
        assert!(t.contains("\t\t\t<DataPath>Подробно</DataPath>\n\t\t\t<CheckBoxType>Auto</CheckBoxType>\n\t\t\t<ContextMenu name=\"ПодробноКонтекстноеМеню\" id=\"5\"/>"));
        let (t, n2) = add_field(&t, None, "Склад", false).unwrap();
        assert_eq!(n2, "Склад1");
        let t = add_command(&t, "Заполнить", "Заполнить").unwrap();
        assert!(add_command(&t, "Заполнить", "").is_none());
        let c = commands(&t);
        assert_eq!((c[0].name.as_str(), c[0].id, c[0].title.as_str(), c[0].action.as_str()), ("Заполнить", 1, "Заполнить", "Заполнить"));
        let (t, b) = add_button(&t, None, "Заполнить").unwrap();
        assert_eq!(b, "КнопкаЗаполнить");
        assert_eq!(used_commands(&t), ["Заполнить"]);
        let t = add_command(&t, "Очистить", "").unwrap();
        assert_eq!(commands(&t)[1].id, 2);
        // the sections stay in place: <Commands> after <Attributes>
        assert!(t.find("<Attributes>").unwrap() < t.find("<Commands>").unwrap() && t.trim_end().ends_with("\t</Commands>\n</Form>"));
    }

    #[test]
    fn events_of_form_and_elements() {
        assert!(events(F, None).is_empty());
        let t = set_event(F, None, "OnOpen", Some("ПриОткрытии")).unwrap();
        assert!(t.contains("\t<AutoCommandBar name=\"ФормаКоманднаяПанель\" id=\"-1\"/>\n\t<Events>\n\t\t<Event name=\"OnOpen\">ПриОткрытии</Event>\n\t</Events>\n\t<ChildItems>"));
        let t = set_event(&t, Some("Склад"), "OnChange", Some("СкладПриИзменении")).unwrap();
        assert!(t.contains("<ExtendedTooltip name=\"СкладРП\" id=\"3\"/>\n\t\t\t<Events>\n\t\t\t\t<Event name=\"OnChange\">СкладПриИзменении</Event>\n\t\t\t</Events>\n\t\t</InputField>"));
        let t = set_event(&t, Some("Склад"), "StartChoice", Some("СкладНачалоВыбора")).unwrap();
        assert_eq!(events(&t, Some("Склад")), [("OnChange".into(), "СкладПриИзменении".into()), ("StartChoice".into(), "СкладНачалоВыбора".into())]);
        assert_eq!(events(&t, None), [("OnOpen".to_string(), "ПриОткрытии".to_string())]);
        let t = set_event(&t, Some("Склад"), "OnChange", None).unwrap();
        let t = set_event(&t, Some("Склад"), "StartChoice", None).unwrap();
        let t = set_event(&t, None, "OnOpen", None).unwrap();
        assert_eq!(t, F);
        assert_eq!(handler_name(Some("Склад"), "При изменении"), "СкладПриИзменении");
        assert_eq!(handler_name(None, "При создании на сервере"), "ПриСозданииНаСервере");
        let m = "&НаКлиенте\nПроцедура СкладПриИзменении(Элемент)\nКонецПроцедуры";
        assert_eq!(procedure_line(m, "складприизменении"), Some(1));
        assert_eq!(procedure_line(m, "Склад"), None);
    }

    #[test]
    fn properties_by_kind() {
        let t = set_prop(F, "Склад", "ReadOnly", Some("true")).unwrap();
        assert!(t.contains("<DataPath>Склад</DataPath>\n\t\t\t<ReadOnly>true</ReadOnly>\n\t\t\t<ContextMenu"));
        assert_eq!(prop(&t, "Склад", "ReadOnly").as_deref(), Some("true"));
        let t = set_prop(&t, "Склад", "Width", Some("20")).unwrap();
        let t = set_prop(&t, "Склад", "ReadOnly", Some("false")).unwrap();
        assert_eq!(prop(&t, "Склад", "ReadOnly").as_deref(), Some("false"));
        let t = set_prop(&t, "Склад", "ReadOnly", None).unwrap();
        let t = set_prop(&t, "Склад", "Width", None).unwrap();
        assert_eq!(t, F);
        assert!(kind_props("InputField").iter().any(|p| p.0 == "MultiLine"));
        assert!(kind_events(Some("Table")).iter().any(|e| e.0 == "Selection"));
    }

    const TS: &str = "<MetaDataObject>\n\t<Document uuid=\"u\">\n\t\t<Properties>\n\t\t\t<Name>Заказ</Name>\n\t\t</Properties>\n\t\t<ChildObjects>\n\t\t\t<Attribute uuid=\"a\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Склад</Name>\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>cfg:CatalogRef.Склады</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Properties>\n\t\t\t</Attribute>\n\t\t\t<TabularSection uuid=\"t\">\n\t\t\t\t<InternalInfo/>\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Товары</Name>\n\t\t\t\t</Properties>\n\t\t\t\t<ChildObjects>\n\t\t\t\t\t<Attribute uuid=\"b\">\n\t\t\t\t\t\t<Properties>\n\t\t\t\t\t\t\t<Name>Цена</Name>\n\t\t\t\t\t\t\t<Type>\n\t\t\t\t\t\t\t\t<v8:Type>xs:decimal</v8:Type>\n\t\t\t\t\t\t\t</Type>\n\t\t\t\t\t\t</Properties>\n\t\t\t\t\t</Attribute>\n\t\t\t\t\t<Attribute uuid=\"c\">\n\t\t\t\t\t\t<Properties>\n\t\t\t\t\t\t\t<Name>Подарок</Name>\n\t\t\t\t\t\t\t<Type>\n\t\t\t\t\t\t\t\t<v8:Type>xs:boolean</v8:Type>\n\t\t\t\t\t\t\t</Type>\n\t\t\t\t\t\t</Properties>\n\t\t\t\t\t</Attribute>\n\t\t\t\t</ChildObjects>\n\t\t\t</TabularSection>\n\t\t\t<Attribute uuid=\"d\">\n\t\t\t\t<Properties>\n\t\t\t\t\t<Name>Комментарий</Name>\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>xs:string</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Properties>\n\t\t\t</Attribute>\n\t\t</ChildObjects>\n\t</Document>\n</MetaDataObject>";

    /// ED-5b: tabular sections and value tables become tables, their attributes columns inside them.
    #[test]
    fn tables_and_columns() {
        let o = object_attributes(TS);
        assert_eq!(o.iter().map(|a| a.path.as_str()).collect::<Vec<_>>(), ["Объект.Склад", "Объект.Товары", "Объект.Товары.Цена", "Объект.Товары.Подарок", "Объект.Комментарий"]);
        assert!(o[1].table && !o[2].table && o[1].ty_words() == "Табличная часть");
        assert_eq!(columns_of(&o, "Объект.Товары").len(), 2);
        assert_eq!(table_of(&o, "Объект.Товары.Цена").map(|a| a.path.as_str()), Some("Объект.Товары"));
        assert!(table_of(&o, "Объект.Склад").is_none());
        // a table with one column, then a column dropped on it, then a field after a column goes after the table
        let (t, n) = add_table(F, Some("Склад"), "Объект.Товары", &[("Объект.Товары.Цена".into(), false)]).unwrap();
        assert_eq!(n, "Товары");
        assert_eq!(table_showing(&t, "Объект.Товары").map(|x| x.name), Some("Товары".into()));
        let (t, c) = add_field(&t, None, "Объект.Товары.Подарок", true).unwrap();
        assert_eq!(c, "ТоварыПодарок");
        let f = formxml::parse(&t);
        let tab = f.find("Товары").unwrap();
        assert_eq!(tab.children.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["ТоварыЦена", "ТоварыПодарок"]);
        assert_eq!(tab.children[1].tag, "CheckBoxField");
        let (t, k) = add_field(&t, Some("ТоварыЦена"), "Объект.Комментарий", false).unwrap();
        let f = formxml::parse(&t);
        assert_eq!(f.items.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Склад", "Товары", k.as_str()]);
        // ids stay unique
        let mut ids: Vec<i64> = t.split('\n').filter_map(|l| formxml::item_head(l).filter(|h| h.0 != "Attribute").map(|h| h.2)).collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
        // a value table of the form and its columns
        let vt = F.replace("\t</Attributes>", "\t\t<Attribute name=\"Список\" id=\"4\">\n\t\t\t<Type>\n\t\t\t\t<v8:Type>v8:ValueTable</v8:Type>\n\t\t\t</Type>\n\t\t\t<Columns>\n\t\t\t\t<Column name=\"Имя\" id=\"1\">\n\t\t\t\t\t<Type>\n\t\t\t\t\t\t<v8:Type>xs:string</v8:Type>\n\t\t\t\t\t</Type>\n\t\t\t\t</Column>\n\t\t\t</Columns>\n\t\t</Attribute>\n\t</Attributes>");
        let a = attributes(&vt);
        assert_eq!(a.iter().map(|x| x.path.as_str()).collect::<Vec<_>>(), ["Объект", "Склад", "Подробно", "Список", "Список.Имя"]);
        assert!(a[3].table && a[3].ty_words() == "Таблица значений");
    }

    /// Every edit of phase 2 on the real processor, and it still builds and comes back.
    #[test]
    fn real_form_phase2_edits_still_build() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/onec-convert/tests/fixtures/tool-xml");
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("tool");
        assert!(std::process::Command::new("cp").arg("-r").arg(&src).arg(&copy).status().unwrap().success());
        let path = copy.join("Tool1C/Forms/Форма/Ext/Form.xml");
        let file = crate::workspace::Text::parse(&std::fs::read(&path).unwrap());
        let a = attributes(&file.text);
        let str_attr = a.iter().find(|x| x.ty == "xs:string" && !used_paths(&file.text).contains(&x.path)).cloned();
        let first = formxml::parse(&file.text).items[0].children[0].name.clone();
        let mut t = file.text.clone();
        if let Some(sa) = &str_attr {
            t = add_field(&t, Some(&first), &sa.path, false).unwrap().0;
        }
        t = add_command(&t, "ПроверкаРедактора", "Проверка редактора").unwrap();
        t = add_button(&t, Some(&first), "ПроверкаРедактора").unwrap().0;
        t = set_event(&t, None, "OnClose", Some("ПриЗакрытии")).unwrap();
        let pages = formxml::parse(&t).items[0].name.clone();
        t = set_prop(&t, &pages, "PagesRepresentation", Some("TabsOnBottom")).unwrap();
        // ED-5b: a second table of the value table «Расширения», with two of its columns
        let cols: Vec<(String, bool)> = columns_of(&a, "Расширения").iter().take(2).map(|c| (c.path.clone(), c.boolean())).collect();
        assert_eq!(cols.len(), 2);
        t = add_table(&t, Some(&first), "Расширения", &cols).unwrap().0;
        file.write(&path, &t).unwrap();
        // the handlers the form names are in the module
        let module = copy.join("Tool1C/Forms/Форма/Ext/Form/Module.bsl");
        let mut m = std::fs::read_to_string(&module).unwrap();
        m.push_str(&handler_stub("ПроверкаРедактора", "Команда", false));
        m.push_str(&handler_stub("ПриЗакрытии", "ЗавершениеРаботы", false));
        std::fs::write(&module, m).unwrap();
        let out = dir.path().join("t.epf");
        onec_convert::api::convert("xml2epf", &copy, &out).unwrap();
        let back = dir.path().join("back");
        std::fs::create_dir_all(&back).unwrap();
        onec_convert::api::convert("epf2xml", &out, &back).unwrap();
        let again = std::fs::read_to_string(back.join("Tool1C/Forms/Форма/Ext/Form.xml")).unwrap();
        assert!(again.contains("<CommandName>Form.Command.ПроверкаРедактора</CommandName>"), "кнопка");
        assert!(again.contains("<Event name=\"OnClose\">ПриЗакрытии</Event>"), "событие");
        assert!(again.contains("<PagesRepresentation>TabsOnBottom</PagesRepresentation>"), "свойство");
        if let Some(sa) = &str_attr {
            assert!(again.contains(&format!("<DataPath>{}</DataPath>", sa.path)), "поле");
        }
        assert!(commands(&again).iter().any(|c| c.name == "ПроверкаРедактора" && c.title == "Проверка редактора"));
        assert!(again.contains("<Table name=\"Расширения1\"") && again.contains("<InputField name=\"Расширения1Имя\""), "таблица");
    }
}
