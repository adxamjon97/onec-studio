//! studio: a configuration as files — a Designer XML dump or a 1C:EDT project (also of an external data
//! processor or report) — and the tree of the configuration's objects and subsystems, from a .1CD or from
//! such files. The Reader opens a folder of sources (and .cf/.cfe/.epf/.erf unpacked to XML) with a
//! [`Db::sources`]: no tables, modules read from the files.

use crate::brace::{self, Node};
use crate::config;
use crate::db::Db;
use crate::modules::Module;
use crate::names::NameMap;
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The `entry` of a module read from a file: its `file` is then the path of the .bsl.
pub const FILE_ENTRY: &str = "@file";
/// The table of the modules of sources (there is none).
pub const TABLE: &str = "@files";

/// Classes of metadata in the order of the Designer: the type in XML and EDT, the folder of the dump and
/// of the EDT project, the class in Russian (plural) as the Reader names it.
pub const CLASSES: &[(&str, &str, &str)] = &[
    ("Subsystem", "Subsystems", "Подсистемы"),
    ("CommonModule", "CommonModules", "ОбщиеМодули"),
    ("SessionParameter", "SessionParameters", "ПараметрыСеанса"),
    ("Role", "Roles", "Роли"),
    ("CommonAttribute", "CommonAttributes", "ОбщиеРеквизиты"),
    ("ExchangePlan", "ExchangePlans", "ПланыОбмена"),
    ("FilterCriterion", "FilterCriteria", "КритерииОтбора"),
    ("EventSubscription", "EventSubscriptions", "ПодпискиНаСобытия"),
    ("ScheduledJob", "ScheduledJobs", "РегламентныеЗадания"),
    ("Bot", "Bots", "Боты"),
    ("FunctionalOption", "FunctionalOptions", "ФункциональныеОпции"),
    ("FunctionalOptionsParameter", "FunctionalOptionsParameters", "ПараметрыФункциональныхОпций"),
    ("DefinedType", "DefinedTypes", "ОпределяемыеТипы"),
    ("SettingsStorage", "SettingsStorages", "ХранилищаНастроек"),
    ("CommonForm", "CommonForms", "ОбщиеФормы"),
    ("CommonCommand", "CommonCommands", "ОбщиеКоманды"),
    ("CommandGroup", "CommandGroups", "ГруппыКоманд"),
    ("CommonTemplate", "CommonTemplates", "ОбщиеМакеты"),
    ("CommonPicture", "CommonPictures", "ОбщиеКартинки"),
    ("XDTOPackage", "XDTOPackages", "XDTOПакеты"),
    ("WebService", "WebServices", "WebСервисы"),
    ("HTTPService", "HTTPServices", "HTTPСервисы"),
    ("WSReference", "WSReferences", "WSСсылки"),
    ("IntegrationService", "IntegrationServices", "СервисыИнтеграции"),
    ("StyleItem", "StyleItems", "ЭлементыСтиля"),
    ("Style", "Styles", "Стили"),
    ("Language", "Languages", "Языки"),
    ("Constant", "Constants", "Константы"),
    ("Catalog", "Catalogs", "Справочники"),
    ("Document", "Documents", "Документы"),
    ("DocumentNumerator", "DocumentNumerators", "НумераторыДокументов"),
    ("Sequence", "Sequences", "Последовательности"),
    ("DocumentJournal", "DocumentJournals", "ЖурналыДокументов"),
    ("Enum", "Enums", "Перечисления"),
    ("Report", "Reports", "Отчеты"),
    ("DataProcessor", "DataProcessors", "Обработки"),
    ("ChartOfCharacteristicTypes", "ChartsOfCharacteristicTypes", "ПланыВидовХарактеристик"),
    ("ChartOfAccounts", "ChartsOfAccounts", "ПланыСчетов"),
    ("ChartOfCalculationTypes", "ChartsOfCalculationTypes", "ПланыВидовРасчета"),
    ("InformationRegister", "InformationRegisters", "РегистрыСведений"),
    ("AccumulationRegister", "AccumulationRegisters", "РегистрыНакопления"),
    ("AccountingRegister", "AccountingRegisters", "РегистрыБухгалтерии"),
    ("CalculationRegister", "CalculationRegisters", "РегистрыРасчета"),
    ("BusinessProcess", "BusinessProcesses", "БизнесПроцессы"),
    ("Task", "Tasks", "Задачи"),
    ("ExternalDataSource", "ExternalDataSources", "ВнешниеИсточникиДанных"),
    ("ExternalDataProcessor", "ExternalDataProcessors", "Обработки"),
    ("ExternalReport", "ExternalReports", "Отчеты"),
];

/// The Russian class of an XML/EDT type («Catalog» → «Справочники»).
pub fn class_of_type(t: &str) -> Option<&'static str> {
    CLASSES.iter().find(|c| c.0 == t).map(|c| c.2)
}

/// The Russian class of a folder of a dump or project («Catalogs» → «Справочники»).
pub fn class_of_folder(f: &str) -> Option<&'static str> {
    CLASSES.iter().find(|c| c.1 == f).map(|c| c.2)
}

/// The place of a class in the tree of the Designer («Конфигурация» first, unknown last).
pub fn class_rank(class: &str) -> usize {
    if class == "Конфигурация" {
        return 0;
    }
    CLASSES.iter().position(|c| c.2 == class).map_or(CLASSES.len() + 1, |i| i + 1)
}

/// The class of a list in the description of the configuration in a .1CD, by the uuid of the list.
/// Checked on the demo base of 8.3: those with a module (see `modules::class_name`) and Роли, Подсистемы,
/// ОбщиеМакеты, ОбщиеКартинки, ПараметрыСеанса, РегламентныеЗадания, ФункциональныеОпции и их параметры,
/// КритерииОтбора, ЭлементыСтиля, Языки, XDTOПакеты, ГруппыКоманд, Боты.
// shortcut: ОбщиеРеквизиты, ПодпискиНаСобытия, ОпределяемыеТипы, Стили, WSСсылки, Последовательности,
// НумераторыДокументов, ВнешниеИсточникиДанных are taken from public lists, not checked on a base.
pub fn class_by_uuid(uuid: &str) -> Option<&'static str> {
    if let Some(c) = crate::modules::class_name(uuid) {
        return Some(c);
    }
    Some(match uuid {
        "37f2fa9a-b276-11d4-9435-004095e12fc7" => "Подсистемы",
        "09736b02-9cac-4e3f-b4f7-d3e9576ab948" => "Роли",
        "0c89c792-16c3-11d5-b96b-0050bae0a95d" => "ОбщиеМакеты",
        "7dcd43d9-aca5-4926-b549-1842e6a4e8cf" => "ОбщиеКартинки",
        "24c43748-c938-45d0-8d14-01424a72b11e" => "ПараметрыСеанса",
        "11bdaf85-d5ad-4d91-bb24-aa0eee139052" => "РегламентныеЗадания",
        "af547940-3268-434f-a3e7-e47d6d2638c3" => "ФункциональныеОпции",
        "30d554db-541e-4f62-8970-a1c6dcfeb2bc" => "ПараметрыФункциональныхОпций",
        "3e7bfcc0-067d-11d6-a3c7-0050bae0a776" => "КритерииОтбора",
        "58848766-36ea-4076-8800-e91eb49590d7" => "ЭлементыСтиля",
        "9cd510ce-abfc-11d4-9434-004095e12fc7" => "Языки",
        "cc9df798-7c94-4616-97d2-7aa0b7bc515e" => "XDTOПакеты",
        "1c57eabe-7349-44b3-b1de-ebfeab67b47d" => "ГруппыКоманд",
        "6e6dc072-b7ac-41e7-8f88-278d25b6da2a" => "Боты",
        "15794563-ccec-41f6-a83c-ec5f7b9a5bc1" => "ОбщиеРеквизиты",
        "4e828da6-0f44-4b5b-b1c0-a2b3cfe7bdcc" => "ПодпискиНаСобытия",
        "c045099e-13b9-4fb6-9d50-fca00202971e" => "ОпределяемыеТипы",
        "3e5404af-6ef8-4c73-ad11-91bd2dfac4c8" => "Стили",
        "d26096fb-7a5d-4df9-af63-47d04771fa9b" => "WSСсылки",
        "bc587f20-35d9-11d6-a3c7-0050bae0a776" => "Последовательности",
        "36a8e346-9aaa-4af9-bdbd-83be3c177977" => "НумераторыДокументов",
        "5274d9fc-9c3a-4a71-8f5e-a0db8ab23de5" => "ВнешниеИсточникиДанных",
        _ => return None,
    })
}

/// A subsystem: its name, what it holds («Справочники.Банки») and the subsystems under it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subsystem {
    pub name: String,
    pub content: Vec<String>,
    pub children: Vec<Subsystem>,
}

/// The objects of a configuration (class, name) and its subsystems.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetaTree {
    pub objects: Vec<(String, String)>,
    pub subsystems: Vec<Subsystem>,
}

impl MetaTree {
    /// The subsystem at `path` («Продажи/Розница»).
    pub fn find(&self, path: &str) -> Option<&Subsystem> {
        let mut list = &self.subsystems;
        let mut found = None;
        for part in path.split('/') {
            let s = list.iter().find(|s| s.name == part)?;
            found = Some(s);
            list = &s.children;
        }
        found
    }

    /// The paths of every subsystem, depth first: («Продажи», 0), («Продажи/Розница», 1)…
    pub fn subsystem_paths(&self) -> Vec<(String, usize)> {
        fn walk(list: &[Subsystem], base: &str, depth: usize, out: &mut Vec<(String, usize)>) {
            for s in list {
                let p = if base.is_empty() { s.name.clone() } else { format!("{base}/{}", s.name) };
                out.push((p.clone(), depth));
                walk(&s.children, &p, depth + 1, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.subsystems, "", 0, &mut out);
        out
    }
}

/// What a subsystem holds with the subsystems under it (as 1C filters by a subsystem): «Класс.Имя».
pub fn members(s: &Subsystem) -> HashSet<String> {
    let mut out: HashSet<String> = s.content.iter().cloned().collect();
    for c in &s.children {
        out.insert(format!("Подсистемы.{}", c.name));
        out.extend(members(c));
    }
    out
}

static CONTENT_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r##"\{"#",157fa490-4ce9-11d4-9415-008048da11f9,\s*\{1,([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\}"##).unwrap()
});
const SUBSYSTEMS: &str = "37f2fa9a-b276-11d4-9435-004095e12fc7";

/// Lists `{uuid,N,uuid…}` of a brace description, as `modules` reads them.
fn lists(n: &Node, out: &mut Vec<(String, Vec<String>)>) {
    let l = n.list();
    if l.len() >= 2 {
        if let (Some(a), Some(b)) = (l[0].text(), l[1].text()) {
            if crate::modules::is_uuid_text(a) && b.parse::<usize>().is_ok_and(|c| l.len() == c + 2) {
                out.push((a.to_string(), l[2..].iter().filter_map(|x| x.text().map(str::to_string)).collect()));
            }
        }
    }
    for x in l {
        lists(x, out);
    }
}

/// The tree of a configuration in a .1CD (`table`: CONFIG or CONFIGSAVE).
pub fn from_db(db: &Db, table: &str, names: &NameMap) -> Result<MetaTree> {
    let Some(root) = config::read_file(db, table, "root")? else { bail!("в {table} нет конфигурации") };
    let conf = brace::utf8_text(&root.inflated())
        .split(',')
        .map(|s| s.trim().to_string())
        .find(|s| crate::modules::is_uuid_text(s))
        .unwrap_or_default();
    let Some(conf_file) = config::read_file(db, table, &conf)? else { bail!("в {table} нет описания конфигурации") };
    let name_of = |u: &str| names.names.get(u).cloned().unwrap_or_else(|| u.to_string());
    let mut tree = MetaTree::default();
    let mut key: HashMap<String, String> = HashMap::new();
    let mut top_subsystems = Vec::new();
    let mut l = Vec::new();
    if let Ok(n) = brace::parse(&brace::utf8_text(&conf_file.inflated())) {
        lists(&n, &mut l);
    }
    for (class_uuid, objs) in l {
        let Some(class) = class_by_uuid(&class_uuid) else { continue };
        for u in objs {
            let name = name_of(&u);
            key.insert(u.clone(), format!("{class}.{name}"));
            tree.objects.push((class.to_string(), name));
            if class_uuid == SUBSYSTEMS {
                top_subsystems.push(u);
            }
        }
    }
    // descriptions of subsystems, level by level
    let mut desc: HashMap<String, String> = HashMap::new();
    let mut want: HashSet<String> = top_subsystems.iter().cloned().collect();
    for _ in 0..8 {
        if want.is_empty() {
            break;
        }
        let files = config::read_files_filtered(db, table, |n| want.contains(n), &crate::NoProgress)?;
        let mut next = HashSet::new();
        for f in files.iter().filter(|f| want.contains(&f.name) && !f.data.is_empty()) {
            let text = brace::utf8_text(&f.inflated());
            if let Ok(n) = brace::parse(&text) {
                let mut l = Vec::new();
                lists(&n, &mut l);
                for (c, kids) in l {
                    if c == SUBSYSTEMS {
                        next.extend(kids.into_iter().filter(|k| !desc.contains_key(k)));
                    }
                }
            }
            desc.insert(f.name.clone(), text);
        }
        want = next;
    }
    fn build(u: &str, desc: &HashMap<String, String>, key: &HashMap<String, String>, name_of: &dyn Fn(&str) -> String, depth: usize) -> Subsystem {
        let mut s = Subsystem { name: name_of(u), ..Default::default() };
        let Some(text) = desc.get(u) else { return s };
        s.content = CONTENT_ITEM.captures_iter(text).filter_map(|c| key.get(&c[1]).cloned()).collect();
        if depth < 8 {
            if let Ok(n) = brace::parse(text) {
                let mut l = Vec::new();
                lists(&n, &mut l);
                for (c, kids) in l {
                    if c == SUBSYSTEMS {
                        s.children.extend(kids.iter().map(|k| build(k, desc, key, name_of, depth + 1)));
                    }
                }
            }
        }
        s
    }
    tree.subsystems = top_subsystems.iter().map(|u| build(u, &desc, &key, &name_of, 0)).collect();
    Ok(tree)
}

/// The folder holding the metadata folders: the folder itself (XML dump) or its `src` (EDT project).
pub fn root(dir: &Path) -> PathBuf {
    let src = dir.join("src");
    if src.is_dir() && !dir.join("Configuration.xml").is_file() {
        src
    } else {
        dir.to_path_buf()
    }
}

/// The folder looks like sources: an XML dump (Configuration.xml or an external object's XML) or an EDT
/// project (`src/Configuration` or `.project`).
pub fn is_sources(dir: &Path) -> bool {
    let r = root(dir);
    dir.join("Configuration.xml").is_file()
        || r.join("Configuration").is_dir()
        || dir.join(".project").is_file()
        || r.join("ExternalDataProcessors").is_dir()
        || r.join("ExternalReports").is_dir()
        || external_xml(dir).is_some()
}

/// An external object's XML dump: (`Имя.xml`, its class).
fn external_xml(dir: &Path) -> Option<(String, &'static str)> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "xml") && p.with_extension("").is_dir() {
            let head: String = std::fs::read_to_string(&p).ok()?.chars().take(4000).collect();
            if head.contains("<ExternalReport") {
                return Some((p.file_stem()?.to_string_lossy().into(), "Отчеты"));
            }
            if head.contains("<ExternalDataProcessor") {
                return Some((p.file_stem()?.to_string_lossy().into(), "Обработки"));
            }
        }
    }
    None
}

fn names_in(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue };
        if stem.starts_with('.') {
            continue;
        }
        if p.is_dir() || p.extension().is_some_and(|x| x == "xml") {
            out.insert(stem);
        }
    }
    out
}

static XML_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<xr:Item[^>]*>([^<]+)</xr:Item>").unwrap());
static MDO_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<content>([^<]+)</content>").unwrap());

/// «Catalog.Банки» → «Справочники.Банки».
fn ref_key(r: &str) -> Option<String> {
    let mut it = r.trim().split('.');
    let (t, n) = (it.next()?, it.next()?);
    Some(format!("{}.{n}", class_of_type(t)?))
}

fn subsystems_in(dir: &Path, depth: usize) -> Vec<Subsystem> {
    if depth > 8 {
        return vec![];
    }
    names_in(dir)
        .into_iter()
        .map(|name| {
            let xml = dir.join(format!("{name}.xml"));
            let mdo = dir.join(&name).join(format!("{name}.mdo"));
            let (text, re) = if xml.is_file() {
                (std::fs::read_to_string(&xml).unwrap_or_default(), &*XML_ITEM)
            } else {
                (std::fs::read_to_string(&mdo).unwrap_or_default(), &*MDO_ITEM)
            };
            Subsystem {
                content: re.captures_iter(&text).filter_map(|c| ref_key(&c[1])).collect(),
                children: subsystems_in(&dir.join(&name).join("Subsystems"), depth + 1),
                name,
            }
        })
        .collect()
}

/// The tree of a configuration in files (XML dump or EDT project): the objects by the folders of classes.
pub fn from_dir(dir: &Path) -> MetaTree {
    let r = root(dir);
    let mut tree = MetaTree::default();
    let mut seen = HashSet::new();
    for (_, folder, class) in CLASSES {
        for name in names_in(&r.join(folder)) {
            if seen.insert(format!("{class}.{name}")) {
                tree.objects.push((class.to_string(), name));
            }
        }
    }
    if let Some((name, class)) = external_xml(dir) {
        tree.objects.push((class.to_string(), name));
    }
    tree.subsystems = subsystems_in(&r.join("Subsystems"), 0);
    tree
}

fn object_kind(class: &str, file: &str) -> String {
    match (class, file) {
        ("ОбщиеМодули" | "HTTPСервисы" | "WebСервисы", "Module") => "Модуль",
        ("ОбщиеКоманды", "CommandModule") => "Модуль команды",
        ("ОбщиеФормы", "Module") => "Модуль формы",
        (_, "ObjectModule") => "Модуль объекта",
        (_, "ManagerModule") => "Модуль менеджера",
        (_, "RecordSetModule") => "Модуль набора записей",
        (_, "ValueManagerModule") => "Модуль менеджера значения",
        (_, "Module") => "Модуль",
        (_, other) => return other.to_string(),
    }
    .to_string()
}

fn conf_kind(file: &str) -> String {
    match file {
        "SessionModule" => "МодульСеанса",
        "ManagedApplicationModule" => "МодульУправляемогоПриложения",
        "OrdinaryApplicationModule" => "МодульОбычногоПриложения",
        "ExternalConnectionModule" => "МодульВнешнегоСоединения",
        other => other,
    }
    .to_string()
}

/// Where a module is, from its path under the root: (class, object, kind), or None for a file that is
/// not a module of an object.
pub fn place(rel: &[String], external: Option<(&str, &'static str)>) -> Option<(String, String, String)> {
    // «Ext» and the «Ext/Form» of a form module are XML's own folders
    let mut c: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < rel.len() {
        if rel[i] == "Ext" {
            if rel.get(i + 1).is_some_and(|x| x == "Form") && rel.get(i + 2).is_some_and(|x| x == "Module.bsl") {
                i += 1;
            }
            i += 1;
            continue;
        }
        c.push(&rel[i]);
        i += 1;
    }
    let file = c.last()?.strip_suffix(".bsl")?.to_string();
    let c = &c[..c.len() - 1];
    let mut parts: Vec<&str> = c.to_vec();
    if parts.is_empty() || parts == ["Configuration"] {
        return Some(("Конфигурация".into(), String::new(), conf_kind(&file)));
    }
    let class = match class_of_folder(parts[0]) {
        Some(cl) => {
            parts.remove(0);
            cl
        }
        None => match external {
            Some((name, cl)) if parts[0] == name => cl,
            _ => return None,
        },
    };
    let object = parts.first()?.to_string();
    match &parts[1..] {
        [] => Some((class.into(), object, object_kind(class, &file))),
        ["Forms", f] => Some((class.into(), object, format!("Форма {f}"))),
        ["Commands", cmd] => Some((class.into(), object, format!("Команда {cmd}"))),
        _ => None,
    }
}

/// Every module of the sources in `dir`, sorted as `modules::list` sorts.
pub fn modules(dir: &Path) -> Result<Vec<Module>> {
    let r = root(dir);
    if !r.is_dir() {
        bail!("нет папки {}", r.display());
    }
    let ext = external_xml(dir);
    let ext = ext.as_ref().map(|(n, c)| (n.as_str(), *c));
    let mut out = Vec::new();
    let mut stack = vec![r.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if name.ends_with(".bsl") {
                let rel: Vec<String> = p.strip_prefix(&r).unwrap_or(&p).components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
                if let Some((class, object, kind)) = place(&rel, ext) {
                    let owner = if object.is_empty() { class.clone() } else { format!("{class}.{object}") };
                    out.push(Module { class, object, kind, file: p.display().to_string(), entry: FILE_ENTRY.into(), owner });
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.class, &a.object, &a.kind).cmp(&(&b.class, &b.object, &b.kind)));
    Ok(out)
}

/// The text of a module file (UTF-8, the BOM dropped).
pub fn read_text(path: &str) -> Result<String> {
    let b = std::fs::read(path).map_err(|e| anyhow::anyhow!("{path}: {e}"))?;
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&b);
    Ok(String::from_utf8_lossy(b).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(p: &str) -> Vec<String> {
        p.split('/').map(str::to_string).collect()
    }

    #[test]
    fn places_of_xml_and_edt_modules() {
        let t = |p: &str| place(&rel(p), None).map(|(a, b, c)| format!("{a}|{b}|{c}"));
        assert_eq!(t("Ext/SessionModule.bsl").unwrap(), "Конфигурация||МодульСеанса");
        assert_eq!(t("Configuration/ManagedApplicationModule.bsl").unwrap(), "Конфигурация||МодульУправляемогоПриложения");
        assert_eq!(t("CommonModules/ОбщегоНазначения/Ext/Module.bsl").unwrap(), "ОбщиеМодули|ОбщегоНазначения|Модуль");
        assert_eq!(t("CommonModules/ОбщегоНазначения/Module.bsl").unwrap(), "ОбщиеМодули|ОбщегоНазначения|Модуль");
        assert_eq!(t("Catalogs/Банки/Ext/ObjectModule.bsl").unwrap(), "Справочники|Банки|Модуль объекта");
        assert_eq!(t("Catalogs/Банки/Forms/ФормаЭлемента/Ext/Form/Module.bsl").unwrap(), "Справочники|Банки|Форма ФормаЭлемента");
        // a form named «Form» in EDT is not taken for XML's folder
        assert_eq!(t("Catalogs/Банки/Forms/Form/Module.bsl").unwrap(), "Справочники|Банки|Форма Form");
        assert_eq!(t("Documents/Заказ/Commands/Печать/Ext/CommandModule.bsl").unwrap(), "Документы|Заказ|Команда Печать");
        assert_eq!(t("CommonForms/Настройки/Ext/Form/Module.bsl").unwrap(), "ОбщиеФормы|Настройки|Модуль формы");
        assert_eq!(t("ExternalDataProcessors/Загрузка/ObjectModule.bsl").unwrap(), "Обработки|Загрузка|Модуль объекта");
        assert!(t("Unknown/X/Module.bsl").is_none());
        let e = place(&rel("Загрузка/Ext/ObjectModule.bsl"), Some(("Загрузка", "Обработки"))).unwrap();
        assert_eq!((e.0.as_str(), e.1.as_str(), e.2.as_str()), ("Обработки", "Загрузка", "Модуль объекта"));
    }

    #[test]
    fn tree_and_modules_of_an_xml_dump_and_an_edt_project() {
        let d = tempfile::tempdir().unwrap();
        let x = d.path().join("xml");
        let w = |p: &str, s: &str| {
            let f = x.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w("Configuration.xml", "<MetaDataObject/>");
        w("Ext/SessionModule.bsl", "\u{feff}Процедура А()\nКонецПроцедуры");
        w("Catalogs/Банки.xml", "<x/>");
        w("Catalogs/Банки/Ext/ObjectModule.bsl", "");
        w("Roles/Админ.xml", "<x/>");
        w("Subsystems/Финансы.xml", "<Content><xr:Item xsi:type=\"xr:MDObjectRef\">Catalog.Банки</xr:Item></Content>");
        w("Subsystems/Финансы/Subsystems/Банк.xml", "<Content><xr:Item>Role.Админ</xr:Item></Content>");
        let t = from_dir(&x);
        assert!(t.objects.contains(&("Роли".into(), "Админ".into())));
        assert!(t.objects.contains(&("Подсистемы".into(), "Финансы".into())));
        assert_eq!(t.subsystem_paths(), [("Финансы".to_string(), 0), ("Финансы/Банк".to_string(), 1)]);
        let m = members(t.find("Финансы").unwrap());
        assert!(m.contains("Справочники.Банки") && m.contains("Роли.Админ") && m.contains("Подсистемы.Банк"));
        let mods = modules(&x).unwrap();
        assert_eq!(mods.len(), 2);
        assert_eq!(read_text(&mods.iter().find(|m| m.class == "Конфигурация").unwrap().file).unwrap(), "Процедура А()\nКонецПроцедуры");
        assert!(is_sources(&x));

        let e = d.path().join("edt");
        let w = |p: &str, s: &str| {
            let f = e.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w(".project", "");
        w("src/Configuration/Configuration.mdo", "");
        w("src/CommonModules/Общий/Module.bsl", "");
        w("src/Subsystems/Продажи/Продажи.mdo", "<content>CommonModule.Общий</content>");
        let t = from_dir(&e);
        assert_eq!(t.find("Продажи").unwrap().content, ["ОбщиеМодули.Общий"]);
        assert_eq!(modules(&e).unwrap()[0].title(), "ОбщиеМодули.Общий.Модуль");
        assert!(is_sources(&e));
    }
}
