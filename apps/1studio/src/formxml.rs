//! The form of a Configurator XML dump (`Forms/<Имя>/Ext/Form.xml`) for «Редактор»: its elements as a tree
//! (for the Reader's sketch of the form, `onec_reader_ui::formview`) and edits of the text — title, visibility,
//! delete, move up and down, add a label or a group. The dump has one tag a line, indented by tabs, so the
//! edits work on lines and leave the rest of the file as it was.

use onec_1cd::forms::{Element, Kind};

/// One element of the form: where it is in the lines of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub tag: String,
    pub name: String,
    pub id: i64,
    /// The first and the last line of the element (the same for `<X …/>`).
    pub start: usize,
    pub end: usize,
    /// Tabs before its tag.
    pub indent: usize,
    pub title: String,
    pub horizontal: bool,
    pub visible: bool,
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    /// The command bar of the form (`AutoCommandBar` of the form itself).
    pub command_bar: Option<Node>,
    /// The elements of `<ChildItems>` of the form.
    pub items: Vec<Node>,
    pub max_id: i64,
}

pub(crate) fn indent_of(line: &str) -> usize {
    line.chars().take_while(|c| *c == '\t').count()
}

/// `<Tag name="X" id="N"` at the start of a line: (tag, name, id, self-closing).
pub(crate) fn item_head(line: &str) -> Option<(String, String, i64, bool)> {
    let t = line.trim_start().strip_prefix('<')?;
    let tag: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == ':').collect();
    let rest = t[tag.len()..].strip_prefix(" name=\"")?;
    let (name, rest) = rest.split_once('"')?;
    let rest = rest.strip_prefix(" id=\"")?;
    let (id, rest) = rest.split_once('"')?;
    Some((tag, unescape(name), id.parse().ok()?, rest.trim_end().ends_with("/>")))
}

pub(crate) fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub(crate) fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The line that closes the element opened at `start` (same indent, `</Tag>`).
pub(crate) fn block_end(lines: &[&str], start: usize, tag: &str, indent: usize) -> usize {
    let close = format!("</{tag}>");
    (start + 1..lines.len()).find(|&i| indent_of(lines[i]) == indent && lines[i].trim() == close).unwrap_or(start)
}

fn node(lines: &[&str], start: usize) -> Option<Node> {
    let (tag, name, id, closed) = item_head(lines[start])?;
    let indent = indent_of(lines[start]);
    let end = if closed { start } else { block_end(lines, start, &tag, indent) };
    let mut n = Node { tag, name, id, start, end, indent, title: String::new(), horizontal: false, visible: true, children: vec![] };
    // its own properties: one tab deeper
    let mut i = start + 1;
    while i < end {
        let l = lines[i];
        if indent_of(l) == indent + 1 {
            let t = l.trim();
            if t == "<Title>" {
                let stop = block_end(lines, i, "Title", indent + 1);
                n.title = (i..stop).find_map(|k| lines[k].trim().strip_prefix("<v8:content>").and_then(|x| x.strip_suffix("</v8:content>"))).map(unescape).unwrap_or_default();
                i = stop;
            } else if let Some(g) = t.strip_prefix("<Group>").and_then(|x| x.strip_suffix("</Group>")) {
                n.horizontal = g.contains("Horizontal");
            } else if t == "<Visible>false</Visible>" {
                n.visible = false;
            } else if t == "<ChildItems>" {
                let stop = block_end(lines, i, "ChildItems", indent + 1);
                n.children = children(lines, i + 1, stop, indent + 2);
                i = stop;
            }
        }
        i += 1;
    }
    Some(n)
}

/// The elements whose tag starts a line of `indent` tabs between `from` and `to`.
fn children(lines: &[&str], from: usize, to: usize, indent: usize) -> Vec<Node> {
    let mut out = Vec::new();
    let mut i = from;
    while i < to {
        if indent_of(lines[i]) == indent {
            if let Some(n) = node(lines, i) {
                i = n.end + 1;
                out.push(n);
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn parse(text: &str) -> Form {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut f = Form::default();
    // the elements of the form are one tab deep (under <Form>)
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if indent_of(l) == 1 {
            let t = l.trim();
            if t.starts_with("<AutoCommandBar ") {
                f.command_bar = node(&lines, i);
            } else if t == "<ChildItems>" {
                let stop = block_end(&lines, i, "ChildItems", 1);
                f.items = children(&lines, i + 1, stop, 2);
                i = stop;
            }
        }
        i += 1;
    }
    f.max_id = lines.iter().filter_map(|l| item_head(l).map(|h| h.2)).max().unwrap_or(0);
    f
}

impl Form {
    /// Every element in the order of the tree, with its depth.
    pub fn flat(&self) -> Vec<(usize, &Node)> {
        fn walk<'a>(n: &'a Node, d: usize, out: &mut Vec<(usize, &'a Node)>) {
            out.push((d, n));
            for c in &n.children {
                walk(c, d + 1, out);
            }
        }
        let mut out = Vec::new();
        for n in &self.items {
            walk(n, 0, &mut out);
        }
        out
    }

    pub fn find(&self, name: &str) -> Option<&Node> {
        self.flat().into_iter().map(|(_, n)| n).find(|n| n.name == name)
    }

    /// The siblings of `name` (the list it is in).
    fn siblings(&self, name: &str) -> Option<&[Node]> {
        fn look<'a>(list: &'a [Node], name: &str) -> Option<&'a [Node]> {
            if list.iter().any(|n| n.name == name) {
                return Some(list);
            }
            list.iter().find_map(|n| look(&n.children, name))
        }
        look(&self.items, name)
    }

    /// The elements as the Reader's sketch draws them (hidden ones left out).
    pub fn elements(&self) -> Vec<Element> {
        fn el(n: &Node) -> Option<Element> {
            if !n.visible {
                return None;
            }
            Some(Element { kind: kind(n), name: n.name.clone(), title: n.title.clone(), children: n.children.iter().filter_map(el).collect() })
        }
        let mut out: Vec<Element> = self.command_bar.iter().map(|c| Element { kind: Kind::CommandBar, name: c.name.clone(), title: String::new(), children: c.children.iter().filter_map(el).collect() }).collect();
        out.extend(self.items.iter().filter_map(el));
        out
    }
}

pub fn kind(n: &Node) -> Kind {
    match n.tag.as_str() {
        "UsualGroup" | "ColumnGroup" => Kind::Group { horizontal: n.horizontal },
        "Pages" => Kind::Pages,
        "Page" => Kind::Page,
        "CommandBar" | "AutoCommandBar" => Kind::CommandBar,
        "ButtonGroup" => Kind::ButtonGroup,
        "Popup" => Kind::Submenu,
        "InputField" => Kind::Input,
        "LabelField" => Kind::Label,
        "CheckBoxField" => Kind::Check,
        "RadioButtonField" => Kind::Radio,
        "PictureField" => Kind::Picture,
        "LabelDecoration" => Kind::Text,
        "PictureDecoration" => Kind::Image,
        "Button" => Kind::Button,
        "Table" => Kind::Table,
        _ => Kind::OtherField,
    }
}

pub(crate) fn join(lines: Vec<String>) -> String {
    lines.join("\n")
}

pub(crate) fn tabs(n: usize) -> String {
    "\t".repeat(n)
}

/// Where a new property goes: after `DataPath` if the element has one, else right after its first line.
fn prop_at(lines: &[String], n: &Node) -> usize {
    let at = n.start + 1;
    if lines.get(at).is_some_and(|l| indent_of(l) == n.indent + 1 && l.trim().starts_with("<DataPath>")) { at + 1 } else { at }
}

/// Opens `<X …/>` into `<X …>` + `</X>`, so properties can go inside; the node's lines are updated.
pub(crate) fn open_up(lines: &mut Vec<String>, n: &mut Node) {
    if n.start == n.end && lines[n.start].trim_end().ends_with("/>") {
        let l = lines[n.start].trim_end().trim_end_matches("/>").to_string() + ">";
        lines[n.start] = l;
        lines.insert(n.start + 1, format!("{}</{}>", tabs(n.indent), n.tag));
        n.end = n.start + 1;
    }
}

/// Sets the title of element `name` (Russian), or removes it when empty. None: no such element.
pub fn set_title(text: &str, name: &str, title: &str) -> Option<String> {
    let mut n = parse(text).find(name)?.clone();
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    open_up(&mut lines, &mut n);
    // the old title block
    let old = (n.start + 1..n.end).find(|&i| indent_of(&lines[i]) == n.indent + 1 && lines[i].trim() == "<Title>");
    let insert_at = if let Some(s) = old {
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let e = block_end(&refs, s, "Title", n.indent + 1);
        lines.drain(s..=e);
        s
    } else {
        prop_at(&lines, &n)
    };
    if !title.is_empty() {
        let d = n.indent + 1;
        let block = [
            format!("{}<Title>", tabs(d)),
            format!("{}<v8:item>", tabs(d + 1)),
            format!("{}<v8:lang>ru</v8:lang>", tabs(d + 2)),
            format!("{}<v8:content>{}</v8:content>", tabs(d + 2), escape(title)),
            format!("{}</v8:item>", tabs(d + 1)),
            format!("{}</Title>", tabs(d)),
        ];
        for (k, l) in block.into_iter().enumerate() {
            lines.insert(insert_at + k, l);
        }
    }
    Some(join(lines))
}

/// Shows or hides element `name` (`<Visible>false</Visible>`).
pub fn set_visible(text: &str, name: &str, visible: bool) -> Option<String> {
    let mut n = parse(text).find(name)?.clone();
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if let Some(i) = (n.start + 1..n.end).find(|&i| indent_of(&lines[i]) == n.indent + 1 && lines[i].trim().starts_with("<Visible>")) {
        lines.remove(i);
        n.end -= 1;
    }
    if !visible {
        open_up(&mut lines, &mut n);
        let at = prop_at(&lines, &n);
        lines.insert(at, format!("{}<Visible>false</Visible>", tabs(n.indent + 1)));
    }
    Some(join(lines))
}

/// Removes element `name` with everything inside it.
pub fn delete(text: &str, name: &str) -> Option<String> {
    let n = parse(text).find(name)?.clone();
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    lines.drain(n.start..=n.end);
    Some(join(lines))
}

/// Moves element `name` one place up (`up`) or down among its siblings. None: it cannot move.
pub fn shift(text: &str, name: &str, up: bool) -> Option<String> {
    let f = parse(text);
    let sib = f.siblings(name)?;
    let i = sib.iter().position(|n| n.name == name)?;
    let j = if up { i.checked_sub(1)? } else { i + 1 };
    if j >= sib.len() {
        return None;
    }
    let (a, b) = if up { (&sib[j], &sib[i]) } else { (&sib[i], &sib[j]) };
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    out.extend(&lines[..a.start]);
    out.extend(&lines[b.start..=b.end]);
    out.extend(&lines[a.end + 1..b.start]);
    out.extend(&lines[a.start..=a.end]);
    out.extend(&lines[b.end + 1..]);
    Some(out.join("\n"))
}

/// What can be added from the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NewKind {
    Label,
    Group,
}

/// Adds a new element after `after` (or at the end of the form): a label decoration or an ordinary group.
/// Returns the text and the name of the new element.
pub fn add(text: &str, after: Option<&str>, what: NewKind, title: &str) -> Option<(String, String)> {
    let f = parse(text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let (at, indent) = match after.and_then(|a| f.find(a)) {
        Some(n) => (n.end + 1, n.indent),
        None => {
            // the end of the <ChildItems> of the form, or a new one before <Attributes>
            let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
            match (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && refs[i].trim() == "<ChildItems>") {
                Some(s) => (block_end(&refs, s, "ChildItems", 1), 2),
                None => {
                    let before = (0..refs.len()).find(|&i| indent_of(refs[i]) == 1 && (refs[i].trim() == "<Attributes>" || refs[i].trim() == "</Form>" || refs[i].trim() == "<Commands>")).or_else(|| (0..refs.len()).rev().find(|&i| refs[i].trim() == "</Form>"))?;
                    lines.insert(before, "\t<ChildItems>".into());
                    lines.insert(before + 1, "\t</ChildItems>".into());
                    (before + 1, 2)
                }
            }
        }
    };
    let (tag, base) = match what {
        NewKind::Label => ("LabelDecoration", "Надпись"),
        NewKind::Group => ("UsualGroup", "Группа"),
    };
    let name = (1..).map(|k| format!("{base}{k}")).find(|n| f.find(n).is_none() && !text.contains(&format!("name=\"{n}\"")))?;
    let mut id = f.max_id;
    let mut next = || {
        id += 1;
        id
    };
    let t = |d: usize| tabs(indent + d);
    let mut block = vec![format!("{}<{tag} name=\"{name}\" id=\"{}\">", t(0), next())];
    if !title.is_empty() {
        block.extend([
            format!("{}<Title>", t(1)),
            format!("{}<v8:item>", t(2)),
            format!("{}<v8:lang>ru</v8:lang>", t(3)),
            format!("{}<v8:content>{}</v8:content>", t(3), escape(title)),
            format!("{}</v8:item>", t(2)),
            format!("{}</Title>", t(1)),
        ]);
    }
    match what {
        NewKind::Label => {
            block.push(format!("{}<ContextMenu name=\"{name}КонтекстноеМеню\" id=\"{}\"/>", t(1), next()));
            block.push(format!("{}<ExtendedTooltip name=\"{name}РасширеннаяПодсказка\" id=\"{}\"/>", t(1), next()));
        }
        NewKind::Group => {
            block.push(format!("{}<Group>Vertical</Group>", t(1)));
            block.push(format!("{}<ExtendedTooltip name=\"{name}РасширеннаяПодсказка\" id=\"{}\"/>", t(1), next()));
        }
    }
    block.push(format!("{}</{tag}>", t(0)));
    for (k, l) in block.into_iter().enumerate() {
        lines.insert(at + k, l);
    }
    Some((join(lines), name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: &str = "<?xml version=\"1.0\"?>\n<Form xmlns=\"x\" version=\"2.18\">\n\t<AutoCommandBar name=\"ФормаКоманднаяПанель\" id=\"-1\"/>\n\t<ChildItems>\n\t\t<UsualGroup name=\"Шапка\" id=\"1\">\n\t\t\t<Group>AlwaysHorizontal</Group>\n\t\t\t<ExtendedTooltip name=\"ШапкаРП\" id=\"2\"/>\n\t\t\t<ChildItems>\n\t\t\t\t<InputField name=\"Склад\" id=\"3\">\n\t\t\t\t\t<DataPath>Объект.Склад</DataPath>\n\t\t\t\t\t<ContextMenu name=\"СкладКМ\" id=\"4\"/>\n\t\t\t\t</InputField>\n\t\t\t\t<InputField name=\"Дата\" id=\"5\">\n\t\t\t\t\t<DataPath>Объект.Дата</DataPath>\n\t\t\t\t\t<Title>\n\t\t\t\t\t\t<v8:item>\n\t\t\t\t\t\t\t<v8:lang>ru</v8:lang>\n\t\t\t\t\t\t\t<v8:content>Дата остатков</v8:content>\n\t\t\t\t\t\t</v8:item>\n\t\t\t\t\t</Title>\n\t\t\t\t</InputField>\n\t\t\t</ChildItems>\n\t\t</UsualGroup>\n\t\t<Table name=\"Товары\" id=\"6\">\n\t\t\t<AutoCommandBar name=\"ТоварыКП\" id=\"7\"/>\n\t\t\t<ChildItems>\n\t\t\t\t<InputField name=\"ТоварыКоличество\" id=\"8\"/>\n\t\t\t</ChildItems>\n\t\t</Table>\n\t</ChildItems>\n\t<Attributes/>\n</Form>";

    fn names(f: &Form) -> Vec<String> {
        f.flat().iter().map(|(d, n)| format!("{d}{}", n.name)).collect()
    }

    #[test]
    fn reads_the_tree() {
        let f = parse(F);
        assert_eq!(names(&f), ["0Шапка", "1Склад", "1Дата", "0Товары", "1ТоварыКоличество"]);
        assert!(f.items[0].horizontal);
        assert_eq!(f.find("Дата").unwrap().title, "Дата остатков");
        assert_eq!(f.command_bar.as_ref().unwrap().id, -1);
        assert_eq!(f.max_id, 8);
        let els = f.elements();
        assert_eq!(els[0].kind, Kind::CommandBar);
        assert_eq!(els[1].kind, Kind::Group { horizontal: true });
        assert_eq!(els[2].kind, Kind::Table);
    }

    #[test]
    fn title_set_changed_and_removed() {
        let t = set_title(F, "Склад", "Склад <основной>").unwrap();
        assert_eq!(parse(&t).find("Склад").unwrap().title, "Склад <основной>");
        assert!(t.contains("\t\t\t\t\t<DataPath>Объект.Склад</DataPath>\n\t\t\t\t\t<Title>"));
        assert!(t.contains("&lt;основной&gt;"));
        let t = set_title(&t, "Дата", "На дату").unwrap();
        assert_eq!(parse(&t).find("Дата").unwrap().title, "На дату");
        let t = set_title(&t, "Дата", "").unwrap();
        assert_eq!(parse(&t).find("Дата").unwrap().title, "");
        // a self-closing element opens up
        let t = set_title(F, "ТоварыКоличество", "Кол-во").unwrap();
        assert_eq!(parse(&t).find("ТоварыКоличество").unwrap().title, "Кол-во");
        assert_eq!(names(&parse(&t)), names(&parse(F)));
        assert!(set_title(F, "Нет", "x").is_none());
    }

    #[test]
    fn visible_delete_and_shift() {
        let t = set_visible(F, "Склад", false).unwrap();
        assert!(!parse(&t).find("Склад").unwrap().visible);
        assert_eq!(parse(&t).elements()[1].children.len(), 1);
        let t = set_visible(&t, "Склад", true).unwrap();
        assert_eq!(t, F);
        let t = delete(F, "Шапка").unwrap();
        assert_eq!(names(&parse(&t)), ["0Товары", "1ТоварыКоличество"]);
        let t = shift(F, "Дата", true).unwrap();
        assert_eq!(names(&parse(&t)), ["0Шапка", "1Дата", "1Склад", "0Товары", "1ТоварыКоличество"]);
        assert_eq!(shift(&t, "Дата", false).unwrap(), F);
        assert!(shift(F, "Шапка", true).is_none());
        assert!(shift(F, "Товары", false).is_none());
        let t = shift(F, "Товары", true).unwrap();
        assert_eq!(names(&parse(&t)), ["0Товары", "1ТоварыКоличество", "0Шапка", "1Склад", "1Дата"]);
    }

    #[test]
    fn adds_labels_and_groups() {
        let (t, n) = add(F, Some("Склад"), NewKind::Label, "Подсказка").unwrap();
        assert_eq!(n, "Надпись1");
        let f = parse(&t);
        assert_eq!(names(&f), ["0Шапка", "1Склад", "1Надпись1", "1Дата", "0Товары", "1ТоварыКоличество"]);
        assert_eq!(f.find("Надпись1").unwrap().id, 9);
        assert_eq!(f.max_id, 11);
        let (t, n) = add(&t, None, NewKind::Group, "").unwrap();
        assert_eq!(n, "Группа1");
        assert_eq!(names(&parse(&t)).last().unwrap(), "0Группа1");
        let (t2, n2) = add(&t, None, NewKind::Label, "").unwrap();
        assert_eq!(n2, "Надпись2");
        assert!(parse(&t2).find("Надпись2").is_some());
    }

    /// The form of a real processor: read, changed, and the processor still builds with our converter.
    #[test]
    fn real_form_edits_still_build() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/onec-convert/tests/fixtures/tool-xml");
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("tool");
        let status = std::process::Command::new("cp").arg("-r").arg(&src).arg(&copy).status().unwrap();
        assert!(status.success());
        let path = copy.join("Tool1C/Forms/Форма/Ext/Form.xml");
        let bytes = std::fs::read(&path).unwrap();
        let file = crate::workspace::Text::parse(&bytes);
        let f = parse(&file.text);
        assert!(f.flat().len() > 30, "{}", f.flat().len());
        assert!(f.find("Страницы").is_some());
        let first = f.items[0].children[0].name.clone();
        let t = set_title(&file.text, &first, "Новая страница").unwrap();
        let (t, _) = add(&t, Some(&first), NewKind::Label, "Надпись из редактора").unwrap();
        let t = shift(&t, &first, false).unwrap();
        file.write(&path, &t).unwrap();
        let out = dir.path().join("t.epf");
        onec_convert::api::convert("xml2epf", &copy, &out).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        // and back: the title is in the built processor
        let back = dir.path().join("back");
        std::fs::create_dir_all(&back).unwrap();
        onec_convert::api::convert("epf2xml", &out, &back).unwrap();
        let again = std::fs::read_to_string(back.join("Tool1C/Forms/Форма/Ext/Form.xml")).unwrap();
        assert!(again.contains("Новая страница") && again.contains("Надпись из редактора"));
    }
}
