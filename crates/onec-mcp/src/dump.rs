//! Read a 1C configuration dumped to XML files (`DESIGNER /DumpConfigToFiles -Format Hierarchical`
//! or `ibcmd infobase config export`): metadata index, objects, modules, forms, code search.
//!
//! Layout: `Configuration.xml`, `<Kinds>/<Name>.xml`, `<Kinds>/<Name>/Ext/*.bsl`,
//! `<Kinds>/<Name>/Forms/<Form>/Ext/Form.xml` and `.../Ext/Form/Module.bsl`.

use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use regex::{Regex, RegexBuilder};
use roxmltree::{Document, Node};
use serde::Serialize;

/// (XML tag, folder, Russian name). The tag is also the English prefix of a full name.
const KINDS: &[(&str, &str, &str)] = &[
    ("Subsystem", "Subsystems", "Подсистема"),
    ("CommonModule", "CommonModules", "ОбщийМодуль"),
    ("SessionParameter", "SessionParameters", "ПараметрСеанса"),
    ("Role", "Roles", "Роль"),
    ("CommonAttribute", "CommonAttributes", "ОбщийРеквизит"),
    ("ExchangePlan", "ExchangePlans", "ПланОбмена"),
    ("FilterCriterion", "FilterCriteria", "КритерийОтбора"),
    (
        "EventSubscription",
        "EventSubscriptions",
        "ПодпискаНаСобытие",
    ),
    ("ScheduledJob", "ScheduledJobs", "РегламентноеЗадание"),
    (
        "FunctionalOption",
        "FunctionalOptions",
        "ФункциональнаяОпция",
    ),
    (
        "FunctionalOptionsParameter",
        "FunctionalOptionsParameters",
        "ПараметрФункциональныхОпций",
    ),
    ("DefinedType", "DefinedTypes", "ОпределяемыйТип"),
    ("SettingsStorage", "SettingsStorages", "ХранилищеНастроек"),
    ("CommonForm", "CommonForms", "ОбщаяФорма"),
    ("CommonCommand", "CommonCommands", "ОбщаяКоманда"),
    ("CommandGroup", "CommandGroups", "ГруппаКоманд"),
    ("CommonTemplate", "CommonTemplates", "ОбщийМакет"),
    ("CommonPicture", "CommonPictures", "ОбщаяКартинка"),
    ("XDTOPackage", "XDTOPackages", "ПакетXDTO"),
    ("WebService", "WebServices", "WebСервис"),
    ("HTTPService", "HTTPServices", "HTTPСервис"),
    ("WSReference", "WSReferences", "WSСсылка"),
    (
        "IntegrationService",
        "IntegrationServices",
        "СервисИнтеграции",
    ),
    ("StyleItem", "StyleItems", "ЭлементСтиля"),
    ("Style", "Styles", "Стиль"),
    ("Language", "Languages", "Язык"),
    ("Constant", "Constants", "Константа"),
    ("Catalog", "Catalogs", "Справочник"),
    ("Document", "Documents", "Документ"),
    (
        "DocumentNumerator",
        "DocumentNumerators",
        "НумераторДокументов",
    ),
    ("Sequence", "Sequences", "Последовательность"),
    ("DocumentJournal", "DocumentJournals", "ЖурналДокументов"),
    ("Enum", "Enums", "Перечисление"),
    ("Report", "Reports", "Отчет"),
    ("DataProcessor", "DataProcessors", "Обработка"),
    (
        "ChartOfCharacteristicTypes",
        "ChartsOfCharacteristicTypes",
        "ПланВидовХарактеристик",
    ),
    ("ChartOfAccounts", "ChartsOfAccounts", "ПланСчетов"),
    (
        "ChartOfCalculationTypes",
        "ChartsOfCalculationTypes",
        "ПланВидовРасчета",
    ),
    (
        "InformationRegister",
        "InformationRegisters",
        "РегистрСведений",
    ),
    (
        "AccumulationRegister",
        "AccumulationRegisters",
        "РегистрНакопления",
    ),
    (
        "AccountingRegister",
        "AccountingRegisters",
        "РегистрБухгалтерии",
    ),
    (
        "CalculationRegister",
        "CalculationRegisters",
        "РегистрРасчета",
    ),
    ("BusinessProcess", "BusinessProcesses", "БизнесПроцесс"),
    ("Task", "Tasks", "Задача"),
    (
        "ExternalDataSource",
        "ExternalDataSources",
        "ВнешнийИсточникДанных",
    ),
    ("Bot", "Bots", "Бот"),
];

fn kind_by_name(s: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    KINDS
        .iter()
        .find(|k| k.0.eq_ignore_ascii_case(s) || k.2.to_lowercase() == s.to_lowercase())
}

/// Metadata object of a file of the dump: `Documents/Заказ/Ext/ObjectModule.bsl` -> `Document.Заказ`,
/// `Ext/SessionModule.bsl` -> `Configuration`; "" when not known.
pub fn mdo_ref(file: &str) -> String {
    let mut parts = file.split('/');
    match (parts.next(), parts.next()) {
        (Some("Ext"), _) => "Configuration".into(),
        (Some(dir), Some(name)) if !name.contains('.') => KINDS
            .iter()
            .find(|k| k.1 == dir)
            .map_or_else(String::new, |k| format!("{}.{name}", k.0)),
        _ => String::new(),
    }
}

fn folder_of(tag: &str) -> String {
    kind_by_name(tag).map_or_else(|| format!("{tag}s"), |k| k.1.to_string())
}

#[derive(Debug, Serialize, PartialEq)]
pub struct MdItem {
    pub full_name: String,
    pub synonym: String,
    pub path: String,
}

#[derive(Debug, Serialize, Default)]
pub struct Field {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub synonym: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<String>,
}

#[derive(Debug, Serialize, Default)]
pub struct Table {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub synonym: String,
    pub attributes: Vec<Field>,
}

#[derive(Debug, Serialize, Default)]
pub struct Object {
    pub full_name: String,
    pub synonym: String,
    pub path: String,
    /// Dimensions, resources, attributes (the tag tells which), enum values, ...
    pub fields: Vec<(String, Field)>,
    pub tabular_sections: Vec<Table>,
    /// Child objects listed by name only: Form, Command, Template, ...
    pub children: Vec<(String, String)>,
    /// Module files of the object and its forms/commands, relative to the dump root.
    pub modules: Vec<String>,
    /// Form.xml files, relative to the dump root.
    pub forms: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Hit {
    pub path: String,
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Method {
    pub path: String,
    pub line: usize,
    pub kind: String,
    pub name: String,
    pub export: bool,
    /// &НаСервере, &НаКлиенте, ... on the line above, if any
    #[serde(skip_serializing_if = "String::is_empty")]
    pub directive: String,
}

#[derive(Debug, Serialize, Default)]
pub struct FormInfo {
    pub path: String,
    pub module: Option<String>,
    /// Form-level events: (event, handler)
    pub events: Vec<(String, String)>,
    /// Element tree, one line per element, indented by depth:
    /// `Type Name [DataPath] {Event=Handler}`.
    pub items: Vec<String>,
    /// (name, type, main)
    pub attributes: Vec<(String, String, bool)>,
    /// (name, action)
    pub commands: Vec<(String, String)>,
}

pub struct Dump {
    root: PathBuf,
}

fn local<'a>(n: &Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && local(c) == name)
}

fn elems<'a, 'i>(n: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(|c| c.is_element())
}

fn text_of(n: Option<Node>) -> String {
    n.and_then(|n| n.text()).unwrap_or("").trim().to_string()
}

/// `<Synonym><v8:item><v8:lang>ru</v8:lang><v8:content>..` -> first content (ru preferred).
fn synonym(props: Option<Node>) -> String {
    let Some(s) = props.and_then(|p| child(p, "Synonym")) else {
        return String::new();
    };
    let items: Vec<(String, String)> = elems(s)
        .map(|i| (text_of(child(i, "lang")), text_of(child(i, "content"))))
        .collect();
    items
        .iter()
        .find(|(l, _)| l == "ru")
        .or(items.first())
        .map(|(_, c)| c.clone())
        .unwrap_or_default()
}

fn types(props: Option<Node>) -> Vec<String> {
    props
        .and_then(|p| child(p, "Type"))
        .map(|t| {
            elems(t)
                .filter(|e| local(e) == "Type" || local(e) == "TypeSet")
                .map(|e| text_of(Some(e)))
                .collect()
        })
        .unwrap_or_default()
}

fn field(n: Node) -> Field {
    let p = child(n, "Properties");
    Field {
        name: text_of(p.and_then(|p| child(p, "Name"))),
        synonym: synonym(p),
        types: types(p),
    }
}

fn read_text(p: &Path) -> Result<String> {
    let raw = fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    let s = String::from_utf8_lossy(&raw).into_owned();
    Ok(s.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(s))
}

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            out.push(p);
        }
    }
}

fn simple_glob(glob: &str) -> Result<Regex> {
    let mut re = String::from("(?i)^");
    for ch in glob.chars() {
        match ch {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    Ok(Regex::new(&re)?)
}

impl Dump {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        if !root.join("Configuration.xml").is_file() {
            bail!(
                "not a configuration dump (no Configuration.xml): {}",
                root.display()
            );
        }
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    }

    /// Resolve a path given by the agent; it must stay inside the dump.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf> {
        let p = Path::new(rel);
        if p.is_absolute()
            || p.components()
                .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        {
            bail!("path must be relative to the dump and must not contain '..': {rel}");
        }
        Ok(self.root.join(p))
    }

    /// Objects from Configuration.xml, optionally of one kind and matching a query
    /// (name or synonym, case-insensitive).
    pub fn list(&self, kind: &str, query: &str) -> Result<Vec<MdItem>> {
        let want = if kind.is_empty() {
            None
        } else {
            Some(
                kind_by_name(kind)
                    .map(|k| k.0)
                    .ok_or_else(|| anyhow!("unknown kind: {kind}"))?,
            )
        };
        let src = read_text(&self.root.join("Configuration.xml"))?;
        let doc = Document::parse(&src)?;
        let cfg = doc
            .descendants()
            .find(|n| local(n) == "Configuration")
            .ok_or_else(|| anyhow!("no <Configuration> in Configuration.xml"))?;
        let q = query.to_lowercase();
        let mut out = Vec::new();
        for n in child(cfg, "ChildObjects").into_iter().flat_map(elems) {
            let tag = local(&n);
            if want.is_some_and(|w| w != tag) {
                continue;
            }
            let name = text_of(Some(n));
            let path = format!("{}/{}.xml", folder_of(tag), name);
            let syn = self.synonym_of(&path);
            if !q.is_empty()
                && !name.to_lowercase().contains(&q)
                && !syn.to_lowercase().contains(&q)
            {
                continue;
            }
            out.push(MdItem {
                full_name: format!("{tag}.{name}"),
                synonym: syn,
                path,
            });
        }
        Ok(out)
    }

    fn synonym_of(&self, rel: &str) -> String {
        let Ok(src) = read_text(&self.root.join(rel)) else {
            return String::new();
        };
        let Ok(doc) = Document::parse(&src) else {
            return String::new();
        };
        let obj = doc.root_element().children().find(|c| c.is_element());
        synonym(obj.and_then(|o| child(o, "Properties")))
    }

    /// "Catalog.Товары" or "Справочник.Товары" -> (tag, name, folder of the object).
    fn split(&self, full: &str) -> Result<(&'static str, String, PathBuf)> {
        let (k, name) = full
            .split_once('.')
            .ok_or_else(|| anyhow!("expected Kind.Name: {full}"))?;
        let kind = kind_by_name(k).ok_or_else(|| anyhow!("unknown kind: {k}"))?;
        if name.contains(['/', '\\', '.']) || name.is_empty() {
            bail!("bad object name: {name}");
        }
        Ok((kind.0, name.to_string(), self.root.join(kind.1).join(name)))
    }

    pub fn object(&self, full: &str) -> Result<Object> {
        let (tag, name, dir) = self.split(full)?;
        let xml = dir.with_extension("xml");
        let src = read_text(&xml)?;
        let doc = Document::parse(&src)?;
        let obj = doc
            .root_element()
            .children()
            .find(|c| c.is_element())
            .ok_or_else(|| anyhow!("empty object file {}", xml.display()))?;
        let mut o = Object {
            full_name: format!("{tag}.{name}"),
            synonym: synonym(child(obj, "Properties")),
            path: self.rel(&xml),
            ..Default::default()
        };
        for c in child(obj, "ChildObjects").into_iter().flat_map(elems) {
            let t = local(&c);
            if t == "TabularSection" {
                let f = field(c);
                o.tabular_sections.push(Table {
                    name: f.name,
                    synonym: f.synonym,
                    attributes: child(c, "ChildObjects")
                        .into_iter()
                        .flat_map(elems)
                        .map(field)
                        .collect(),
                });
            } else if child(c, "Properties").is_some() {
                o.fields.push((t.to_string(), field(c)));
            } else {
                o.children.push((t.to_string(), text_of(Some(c))));
            }
        }
        let mut files = Vec::new();
        walk(&dir, "bsl", &mut files);
        o.modules = files.iter().map(|p| self.rel(p)).collect();
        let mut xmls = Vec::new();
        walk(&dir.join("Forms"), "xml", &mut xmls);
        o.forms = xmls
            .iter()
            .filter(|p| p.file_name().is_some_and(|f| f == "Form.xml"))
            .map(|p| self.rel(p))
            .collect();
        Ok(o)
    }

    /// Module text with line numbers. `from`/`to` are 1-based and inclusive; 0 = no limit.
    pub fn read_module(&self, rel: &str, from: usize, to: usize) -> Result<String> {
        let text = read_text(&self.resolve(rel)?)?;
        let from = from.max(1);
        let mut out = String::new();
        for (i, ln) in text.lines().enumerate().skip(from - 1) {
            if to != 0 && i + 1 > to {
                break;
            }
            out.push_str(&format!("{:>5}  {}\n", i + 1, ln));
        }
        Ok(out)
    }

    fn modules(&self, glob: &str) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        walk(&self.root, "bsl", &mut files);
        if glob.is_empty() {
            return Ok(files);
        }
        let g = simple_glob(glob)?;
        Ok(files
            .into_iter()
            .filter(|p| g.is_match(&self.rel(p)))
            .collect())
    }

    /// Regex search over .bsl modules; `glob` filters paths (e.g. "Documents/*").
    pub fn search(
        &self,
        pattern: &str,
        glob: &str,
        ignore_case: bool,
        limit: usize,
    ) -> Result<Vec<Hit>> {
        let re = RegexBuilder::new(pattern)
            .case_insensitive(ignore_case)
            .build()?;
        let mut hits = Vec::new();
        for p in self.modules(glob)? {
            let text = read_text(&p)?;
            for (i, ln) in text.lines().enumerate() {
                if re.is_match(ln) {
                    hits.push(Hit {
                        path: self.rel(&p),
                        line: i + 1,
                        text: ln.trim().to_string(),
                    });
                    if hits.len() >= limit {
                        return Ok(hits);
                    }
                }
            }
        }
        Ok(hits)
    }

    /// Definitions of a procedure/function (any module) and the places that call it.
    pub fn find_method(&self, name: &str, limit: usize) -> Result<(Vec<Method>, Vec<Hit>)> {
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() {
            bail!("method name must be an identifier: {name}");
        }
        let def = RegexBuilder::new(&format!(
            r"^\s*(Процедура|Функция|Procedure|Function)\s+({name})\s*\((.*)$"
        ))
        .case_insensitive(true)
        .build()?;
        let call = RegexBuilder::new(&format!(r"(^|[^\w.])({name})\s*\(|\.({name})\s*\("))
            .case_insensitive(true)
            .build()?;
        let export = RegexBuilder::new(r"\)\s*(Экспорт|Export)\b")
            .case_insensitive(true)
            .build()?;
        let (mut defs, mut calls) = (Vec::new(), Vec::new());
        for p in self.modules("")? {
            let text = read_text(&p)?;
            let lines: Vec<&str> = text.lines().collect();
            let code = code_only(&lines);
            for (i, ln) in lines.iter().enumerate() {
                if let Some(m) = def.captures(ln) {
                    let prev = if i > 0 { lines[i - 1].trim() } else { "" };
                    defs.push(Method {
                        path: self.rel(&p),
                        line: i + 1,
                        kind: m[1].to_string(),
                        name: m[2].to_string(),
                        export: export.is_match(ln),
                        directive: if prev.starts_with('&') {
                            prev.to_string()
                        } else {
                            String::new()
                        },
                    });
                } else if calls.len() < limit && call.is_match(&code[i]) {
                    calls.push(Hit {
                        path: self.rel(&p),
                        line: i + 1,
                        text: ln.trim().to_string(),
                    });
                }
            }
        }
        Ok((defs, calls))
    }

    /// Find Form.xml for "Catalog.Товары.Form.ФормаЭлемента", "CommonForm.Имя" or a relative path.
    pub fn form_path(&self, spec: &str) -> Result<PathBuf> {
        if spec.ends_with(".xml") {
            return self.resolve(spec);
        }
        let parts: Vec<&str> = spec.split('.').collect();
        match parts.as_slice() {
            [k, name] if kind_by_name(k).is_some_and(|k| k.0 == "CommonForm") => {
                let (_, _, dir) = self.split(&format!("CommonForm.{name}"))?;
                Ok(dir.join("Ext").join("Form.xml"))
            }
            [k, name, f, form] if matches!(f.to_lowercase().as_str(), "form" | "форма") => {
                if form.contains(['/', '\\']) {
                    bail!("bad form name: {form}");
                }
                let (_, _, dir) = self.split(&format!("{k}.{name}"))?;
                Ok(dir.join("Forms").join(form).join("Ext").join("Form.xml"))
            }
            _ => bail!("expected Kind.Name.Form.FormName, CommonForm.Name or a path to Form.xml"),
        }
    }

    pub fn form(&self, spec: &str) -> Result<FormInfo> {
        let path = self.form_path(spec)?;
        let src = read_text(&path)?;
        let doc = Document::parse(&src)?;
        let root = doc.root_element();
        let module = path.with_file_name("Form").join("Module.bsl");
        let mut f = FormInfo {
            path: self.rel(&path),
            module: module.is_file().then(|| self.rel(&module)),
            events: events(root),
            ..Default::default()
        };
        if let Some(items) = child(root, "ChildItems") {
            item_lines(items, 0, &mut f.items);
        }
        for a in child(root, "Attributes").into_iter().flat_map(elems) {
            let ty = child(a, "Type")
                .map(|t| {
                    elems(t)
                        .map(|e| text_of(Some(e)))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let main = text_of(child(a, "MainAttribute")) == "true";
            f.attributes
                .push((a.attribute("name").unwrap_or("").to_string(), ty, main));
        }
        for c in child(root, "Commands").into_iter().flat_map(elems) {
            f.commands.push((
                c.attribute("name").unwrap_or("").to_string(),
                text_of(child(c, "Action")),
            ));
        }
        Ok(f)
    }
}

/// Lines with string literals (also multi-line `|` strings such as query texts) and
/// `//` comments blanked out, so a call match is real code.
fn code_only(lines: &[&str]) -> Vec<String> {
    let mut in_str = false;
    lines
        .iter()
        .map(|ln| {
            let mut out = String::with_capacity(ln.len());
            let mut chars = ln.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '"' {
                    in_str = !in_str; // "" inside a string toggles twice
                    out.push(' ');
                } else if in_str {
                    out.push(' ');
                } else if c == '/' && chars.peek() == Some(&'/') {
                    break;
                } else {
                    out.push(c);
                }
            }
            out
        })
        .collect()
}

fn events(n: Node) -> Vec<(String, String)> {
    child(n, "Events")
        .into_iter()
        .flat_map(elems)
        .map(|e| {
            (
                e.attribute("name").unwrap_or("").to_string(),
                text_of(Some(e)),
            )
        })
        .collect()
}

fn item_lines(items: Node, depth: usize, out: &mut Vec<String>) {
    for it in elems(items) {
        let mut s = format!(
            "{}{} {}",
            "  ".repeat(depth),
            local(&it),
            it.attribute("name").unwrap_or("")
        );
        let dp = text_of(child(it, "DataPath"));
        if !dp.is_empty() {
            s.push_str(&format!(" [{dp}]"));
        }
        let ev = events(it);
        if !ev.is_empty() {
            let e: Vec<String> = ev.iter().map(|(k, v)| format!("{k}={v}")).collect();
            s.push_str(&format!(" {{{}}}", e.join(", ")));
        }
        out.push(s);
        if let Some(ch) = child(it, "ChildItems") {
            item_lines(ch, depth + 1, out);
        }
    }
}
