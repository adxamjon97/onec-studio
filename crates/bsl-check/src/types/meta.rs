//! The types of the configuration being checked, read from its sources next to the module: an XML dump
//! (`Configuration.xml`, `Catalogs/X.xml`, `CommonModules/X/Ext/Module.bsl`) or an EDT project
//! (`src/Configuration/Configuration.mdo`, `src/Catalogs/X/X.mdo`, `src/CommonModules/X/Module.bsl`).
//! Only what a strict module asks for is read, once per run.
use super::{Ty, TySet};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// A kind of objects: its folder and the names of its types.
pub struct Kind {
    pub dir: &'static str,
    /// `Справочники`, `Catalogs`.
    pub collection: (&'static str, &'static str),
    /// `СправочникСсылка`, `CatalogRef`.
    pub reference: Option<(&'static str, &'static str)>,
    pub object: Option<(&'static str, &'static str)>,
    pub manager: (&'static str, &'static str),
    /// The standard attributes of the reference and the object.
    pub standard: &'static [(&'static str, &'static str)],
    /// The methods of the manager: name → what it returns (`@ref`, `@object`, or a type).
    pub manager_methods: &'static [(&'static str, &'static str)],
    /// Can the check say «no such method / property» for this kind?
    pub closed: bool,
}

const CATALOG_STD: &[(&str, &str)] = &[
    ("Ссылка", "@ref"), ("Код", "Строка, Число"), ("Наименование", "Строка"), ("ПометкаУдаления", "Булево"),
    ("Предопределенный", "Булево"), ("ИмяПредопределенныхДанных", "Строка"), ("Родитель", "@ref"), ("Владелец", ""),
    ("ЭтоГруппа", "Булево"), ("ВерсияДанных", "Строка"), ("ДополнительныеСвойства", "Структура"), ("ОбменДанными", ""),
];
const DOCUMENT_STD: &[(&str, &str)] = &[
    ("Ссылка", "@ref"), ("Номер", "Строка, Число"), ("Дата", "Дата"), ("Проведен", "Булево"), ("ПометкаУдаления", "Булево"),
    ("ВерсияДанных", "Строка"), ("Движения", ""), ("ДополнительныеСвойства", "Структура"), ("ОбменДанными", ""),
    ("МоментВремени", ""), ("РегистрироватьДвижения", ""),
];
const CHART_STD: &[(&str, &str)] = &[
    ("Ссылка", "@ref"), ("Код", "Строка, Число"), ("Наименование", "Строка"), ("ПометкаУдаления", "Булево"),
    ("Предопределенный", "Булево"), ("ИмяПредопределенныхДанных", "Строка"), ("Родитель", "@ref"), ("ЭтоГруппа", "Булево"),
    ("ТипЗначения", "ОписаниеТипов"), ("ВерсияДанных", "Строка"), ("ДополнительныеСвойства", "Структура"), ("ОбменДанными", ""),
    ("Порядок", ""), ("Вид", ""), ("Забалансовый", "Булево"), ("ВидыСубконто", ""), ("ЭтоЭтотУзел", "Булево"),
];
const REF_MANAGER: &[(&str, &str)] = &[
    ("НайтиПоКоду", "@ref"), ("НайтиПоНаименованию", "@ref"), ("НайтиПоРеквизиту", "@ref"), ("НайтиПоНомеру", "@ref"),
    ("СоздатьЭлемент", "@object"), ("СоздатьГруппу", "@object"), ("СоздатьДокумент", "@object"), ("ПустаяСсылка", "@ref"),
    ("ПолучитьСсылку", "@ref"), ("Выбрать", ""), ("ВыбратьИерархически", ""), ("ПолучитьФорму", ""), ("ПолучитьФормуВыбора", ""),
    ("ПолучитьФормуСписка", ""), ("ПолучитьФормуНовогоЭлемента", ""), ("ПолучитьФормуНовойГруппы", ""), ("ПолучитьМакет", ""),
    ("ПолучитьДанныеВыбора", "СписокЗначений"), ("ПолучитьИмяПредопределенного", "Строка"), ("ЭтотУзел", "@ref"),
    ("ВыбратьИзменения", ""), ("ЗарегистрироватьИзменения", ""), ("УдалитьРегистрациюИзменений", ""),
    ("ПолучитьДоступныеКоды", ""), ("Пустая", "Булево"),
];
const ENUM_MANAGER: &[(&str, &str)] = &[
    ("ПустаяСсылка", "@ref"), ("Индекс", "Число"), ("Количество", "Число"), ("Получить", "@ref"),
    ("ПолучитьФорму", ""), ("ПолучитьФормуВыбора", ""), ("ПолучитьФормуСписка", ""), ("ПолучитьМакет", ""),
    ("ПолучитьДанныеВыбора", "СписокЗначений"),
];

pub static KINDS: &[Kind] = &[
    Kind { dir: "Catalogs", collection: ("Справочники", "Catalogs"), reference: Some(("СправочникСсылка", "CatalogRef")), object: Some(("СправочникОбъект", "CatalogObject")), manager: ("СправочникМенеджер", "CatalogManager"), standard: CATALOG_STD, manager_methods: REF_MANAGER, closed: true },
    Kind { dir: "Documents", collection: ("Документы", "Documents"), reference: Some(("ДокументСсылка", "DocumentRef")), object: Some(("ДокументОбъект", "DocumentObject")), manager: ("ДокументМенеджер", "DocumentManager"), standard: DOCUMENT_STD, manager_methods: REF_MANAGER, closed: true },
    Kind { dir: "Enums", collection: ("Перечисления", "Enums"), reference: Some(("ПеречислениеСсылка", "EnumRef")), object: None, manager: ("ПеречислениеМенеджер", "EnumManager"), standard: &[], manager_methods: ENUM_MANAGER, closed: true },
    Kind { dir: "ChartsOfCharacteristicTypes", collection: ("ПланыВидовХарактеристик", "ChartsOfCharacteristicTypes"), reference: Some(("ПланВидовХарактеристикСсылка", "ChartOfCharacteristicTypesRef")), object: Some(("ПланВидовХарактеристикОбъект", "ChartOfCharacteristicTypesObject")), manager: ("ПланВидовХарактеристикМенеджер", "ChartOfCharacteristicTypesManager"), standard: CHART_STD, manager_methods: REF_MANAGER, closed: true },
    Kind { dir: "ChartsOfAccounts", collection: ("ПланыСчетов", "ChartsOfAccounts"), reference: Some(("ПланСчетовСсылка", "ChartOfAccountsRef")), object: Some(("ПланСчетовОбъект", "ChartOfAccountsObject")), manager: ("ПланСчетовМенеджер", "ChartOfAccountsManager"), standard: CHART_STD, manager_methods: REF_MANAGER, closed: false },
    Kind { dir: "ChartsOfCalculationTypes", collection: ("ПланыВидовРасчета", "ChartsOfCalculationTypes"), reference: Some(("ПланВидовРасчетаСсылка", "ChartOfCalculationTypesRef")), object: Some(("ПланВидовРасчетаОбъект", "ChartOfCalculationTypesObject")), manager: ("ПланВидовРасчетаМенеджер", "ChartOfCalculationTypesManager"), standard: CHART_STD, manager_methods: REF_MANAGER, closed: false },
    Kind { dir: "ExchangePlans", collection: ("ПланыОбмена", "ExchangePlans"), reference: Some(("ПланОбменаСсылка", "ExchangePlanRef")), object: Some(("ПланОбменаОбъект", "ExchangePlanObject")), manager: ("ПланОбменаМенеджер", "ExchangePlanManager"), standard: CHART_STD, manager_methods: REF_MANAGER, closed: false },
    Kind { dir: "BusinessProcesses", collection: ("БизнесПроцессы", "BusinessProcesses"), reference: Some(("БизнесПроцессСсылка", "BusinessProcessRef")), object: Some(("БизнесПроцессОбъект", "BusinessProcessObject")), manager: ("БизнесПроцессМенеджер", "BusinessProcessManager"), standard: DOCUMENT_STD, manager_methods: REF_MANAGER, closed: false },
    Kind { dir: "Tasks", collection: ("Задачи", "Tasks"), reference: Some(("ЗадачаСсылка", "TaskRef")), object: Some(("ЗадачаОбъект", "TaskObject")), manager: ("ЗадачаМенеджер", "TaskManager"), standard: DOCUMENT_STD, manager_methods: REF_MANAGER, closed: false },
    Kind { dir: "InformationRegisters", collection: ("РегистрыСведений", "InformationRegisters"), reference: None, object: None, manager: ("РегистрСведенийМенеджер", "InformationRegisterManager"), standard: &[], manager_methods: &[], closed: false },
    Kind { dir: "AccumulationRegisters", collection: ("РегистрыНакопления", "AccumulationRegisters"), reference: None, object: None, manager: ("РегистрНакопленияМенеджер", "AccumulationRegisterManager"), standard: &[], manager_methods: &[], closed: false },
    Kind { dir: "AccountingRegisters", collection: ("РегистрыБухгалтерии", "AccountingRegisters"), reference: None, object: None, manager: ("РегистрБухгалтерииМенеджер", "AccountingRegisterManager"), standard: &[], manager_methods: &[], closed: false },
    Kind { dir: "Constants", collection: ("Константы", "Constants"), reference: None, object: None, manager: ("КонстантаМенеджер", "ConstantManager"), standard: &[], manager_methods: &[], closed: false },
    Kind { dir: "DataProcessors", collection: ("Обработки", "DataProcessors"), reference: None, object: Some(("ОбработкаОбъект", "DataProcessorObject")), manager: ("ОбработкаМенеджер", "DataProcessorManager"), standard: &[], manager_methods: &[], closed: false },
    Kind { dir: "Reports", collection: ("Отчеты", "Reports"), reference: None, object: Some(("ОтчетОбъект", "ReportObject")), manager: ("ОтчетМенеджер", "ReportManager"), standard: &[], manager_methods: &[], closed: false },
];

/// The Russian name of a kind of type written in English (`CatalogRef` → `СправочникСсылка`).
pub fn russian_kind(k: &str) -> Option<&'static str> {
    let l = k.to_lowercase();
    for kind in KINDS {
        for (ru, en) in [kind.reference, kind.object, Some(kind.manager)].into_iter().flatten() {
            if l == en.to_lowercase() || l == ru.to_lowercase() {
                return Some(ru);
            }
        }
    }
    None
}

/// `СправочникСсылка.X`, `ДокументСсылка.X`...: a reference to an object of the base.
pub fn is_ref(name: &str) -> bool {
    let head = name.split('.').next().unwrap_or("").to_lowercase();
    KINDS.iter().any(|k| k.reference.is_some_and(|r| r.0.to_lowercase() == head))
}

/// What a type of the configuration is: (kind, which of its types, object name).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Ref,
    Object,
    Manager,
}

pub fn split_type(name: &str) -> Option<(&'static Kind, Role, String)> {
    let (head, obj) = name.split_once('.')?;
    let h = head.to_lowercase();
    for k in KINDS {
        if k.reference.is_some_and(|r| r.0.to_lowercase() == h) {
            return Some((k, Role::Ref, obj.to_string()));
        }
        if k.object.is_some_and(|r| r.0.to_lowercase() == h) {
            return Some((k, Role::Object, obj.to_string()));
        }
        if k.manager.0.to_lowercase() == h {
            return Some((k, Role::Manager, obj.to_string()));
        }
    }
    None
}

/// The collection a global name is (`Справочники`, `Catalogs`).
pub fn collection(global: &str) -> Option<&'static Kind> {
    let l = global.to_lowercase();
    KINDS.iter().find(|k| k.collection.0.to_lowercase() == l || k.collection.1.to_lowercase() == l)
}

/// One object of the configuration, as far as the check needs it.
#[derive(Debug, Default)]
pub struct Obj {
    /// Attributes (with dimensions and resources) → their types.
    pub attrs: BTreeMap<String, TySet>,
    /// Tabular sections: name → the attributes of a row with their types.
    pub tables: Vec<(String, BTreeMap<String, TySet>)>,
    /// Enum values or predefined items.
    pub values: Vec<String>,
    /// An object of the base configuration taken into an extension: it has more than the extension shows.
    pub adopted: bool,
    /// Export methods of the object module and of the manager module (lowercase names).
    pub object_methods: Option<Vec<String>>,
    pub manager_methods: Option<Vec<String>>,
    /// Methods of the manager module marked «Устарела.» (lowercase name → the text after the mark).
    pub manager_deprecated: Vec<(String, String)>,
}

/// An export method of a common module.
#[derive(Debug, Clone)]
pub struct Export {
    pub name: String,
    pub function: bool,
    pub params: Vec<(String, TySet)>,
    pub returns: TySet,
}

/// A common module: its export methods; `adopted` — of the base configuration (it has more).
#[derive(Debug, Default)]
pub struct Common {
    pub exports: Vec<Export>,
    /// Export methods marked «Устарела.» (lowercase name → the text after the mark).
    pub deprecated: Vec<(String, String)>,
    /// All methods of the module, export or not (lowercase names).
    pub methods: Vec<String>,
    /// `Привилегированный`: runs without access checks.
    pub privileged: bool,
    pub adopted: bool,
}

pub struct Meta {
    pub root: PathBuf,
    pub edt: bool,
    /// An extension: the base configuration has objects and methods it does not show.
    pub extension: bool,
    objects: Mutex<HashMap<String, Option<Arc<Obj>>>>,
    commons: Mutex<HashMap<String, Option<Arc<Common>>>>,
    /// `AccumulationRegister.Продажи` (lowercase) → the documents that write it (read once).
    recorders: OnceLock<HashMap<String, Vec<String>>>,
    /// The export methods of the global common modules (lowercase), read once.
    globals: OnceLock<std::collections::HashSet<String>>,
}

thread_local! {
    /// The configuration of the module being checked on this thread.
    static CURRENT: RefCell<Option<Arc<Meta>>> = const { RefCell::new(None) };
}

pub fn set_current(m: Option<Arc<Meta>>) {
    CURRENT.with(|c| *c.borrow_mut() = m);
}

pub fn current() -> Option<Arc<Meta>> {
    CURRENT.with(|c| c.borrow().clone())
}

/// Does the configuration have this type (so its members can be checked)?
pub fn known_type(name: &str) -> bool {
    let Some((k, _, obj)) = split_type(name) else { return false };
    k.closed && current().is_some_and(|m| m.object(k, &obj).is_some())
}

/// The configuration a module belongs to: the folder above it with `Configuration.xml` or
/// `src/Configuration/Configuration.mdo` (read once per run).
pub fn for_path(module: &str) -> Option<Arc<Meta>> {
    static ALL: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Meta>>>>> = OnceLock::new();
    let p = Path::new(module);
    let mut dir = p.parent()?;
    let root = loop {
        if dir.join("Configuration.xml").is_file() {
            break Some((dir.to_path_buf(), false));
        }
        if dir.join("Configuration").join("Configuration.mdo").is_file() {
            break Some((dir.to_path_buf(), true));
        }
        match dir.parent() {
            Some(d) => dir = d,
            None => break None,
        }
    }?;
    let all = ALL.get_or_init(Default::default);
    let mut g = all.lock().ok()?;
    g.entry(root.0.clone())
        .or_insert_with(|| Some(Meta::at(&root.0, root.1)))
        .clone()
}

impl Meta {
    /// A configuration for the tests: its root folder.
    pub fn at(root: &Path, edt: bool) -> Arc<Meta> {
        let cfg = if edt { root.join("Configuration").join("Configuration.mdo") } else { root.join("Configuration.xml") };
        let head = std::fs::read_to_string(cfg).map(|t| t.chars().take(20_000).collect::<String>()).unwrap_or_default();
        let extension = head.contains("<ConfigurationExtensionPurpose>") || head.contains("<configurationExtensionPurpose>");
        Arc::new(Meta { root: root.to_path_buf(), edt, extension, objects: Default::default(), commons: Default::default(), recorders: OnceLock::new(), globals: OnceLock::new() })
    }

    fn object_dir(&self, k: &Kind, name: &str) -> PathBuf {
        self.root.join(k.dir).join(name)
    }

    pub fn object_file(&self, k: &Kind, name: &str) -> PathBuf {
        if self.edt { self.root.join(k.dir).join(name).join(format!("{name}.mdo")) } else { self.root.join(k.dir).join(format!("{name}.xml")) }
    }

    fn module_file(&self, k: &Kind, name: &str, module: &str) -> PathBuf {
        if self.edt { self.object_dir(k, name).join(format!("{module}.bsl")) } else { self.object_dir(k, name).join("Ext").join(format!("{module}.bsl")) }
    }

    /// The object, read on first use; `None` — there is no such object.
    pub fn object(&self, k: &Kind, name: &str) -> Option<Arc<Obj>> {
        let key = format!("{}/{}", k.dir, name.to_lowercase());
        if let Some(o) = self.objects.lock().ok()?.get(&key) {
            return o.clone();
        }
        let o = self.read_object(k, name).map(Arc::new);
        self.objects.lock().ok()?.insert(key, o.clone());
        o
    }

    fn read_object(&self, k: &Kind, name: &str) -> Option<Obj> {
        let text = std::fs::read_to_string(self.object_file(k, name)).ok()?;
        let mut o = Obj { adopted: is_adopted(&text), ..Default::default() };
        if self.edt {
            read_mdo(&text, &mut o);
        } else {
            read_xml(&text, &mut o);
        }
        let exports = |module: &str| std::fs::read_to_string(self.module_file(k, name, module)).ok().map(|t| export_names(&t));
        o.object_methods = exports("ObjectModule");
        o.manager_methods = exports("ManagerModule");
        o.manager_deprecated = std::fs::read_to_string(self.module_file(k, name, "ManagerModule")).map(|t| deprecated_exports(&t)).unwrap_or_default();
        // an object without its module (none written) has no own methods
        if o.object_methods.is_none() {
            o.object_methods = Some(vec![]);
        }
        if o.manager_methods.is_none() {
            o.manager_methods = Some(vec![]);
        }
        Some(o)
    }

    /// The export methods of a common module; `None` — no such module.
    pub fn common(&self, name: &str) -> Option<Arc<Common>> {
        let key = name.to_lowercase();
        if let Some(c) = self.commons.lock().ok()?.get(&key) {
            return c.clone();
        }
        let dir = self.root.join("CommonModules").join(name);
        let file = if self.edt { dir.join("Module.bsl") } else { dir.join("Ext").join("Module.bsl") };
        let desc = if self.edt { dir.join(format!("{name}.mdo")) } else { self.root.join("CommonModules").join(format!("{name}.xml")) };
        let c = std::fs::read_to_string(&desc).ok().map(|d| {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            Arc::new(Common { exports: super::docs::exports(&text), deprecated: deprecated_exports(&text), methods: method_names(&text), privileged: d.contains("<Privileged>true</Privileged>") || d.contains("<privileged>true</privileged>"), adopted: is_adopted(&d) })
        });
        self.commons.lock().ok()?.insert(key, c.clone());
        c
    }

    /// The documents whose movements go to a register (`AccumulationRegister`, `Продажи`): the types of its
    /// `Регистратор`. Empty in an extension that does not show them.
    pub fn recorders(&self, register_kind: &str, name: &str) -> Vec<String> {
        let all = self.recorders.get_or_init(|| {
            let mut m: HashMap<String, Vec<String>> = HashMap::new();
            let Ok(rd) = std::fs::read_dir(self.root.join("Documents")) else { return m };
            let mut docs: Vec<(String, PathBuf)> = rd
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    let n = p.file_stem()?.to_string_lossy().to_string();
                    if self.edt {
                        let f = p.join(format!("{n}.mdo"));
                        f.is_file().then_some((n, f))
                    } else {
                        (p.extension()? == "xml").then_some((n, p))
                    }
                })
                .collect();
            docs.sort();
            for (doc, file) in docs {
                let Ok(text) = std::fs::read_to_string(&file) else { continue };
                let block = if self.edt {
                    all(&text, "registerRecords").into_iter().map(str::trim).collect::<Vec<_>>()
                } else {
                    all(first(&text, "RegisterRecords"), "xr:Item").into_iter().map(str::trim).collect()
                };
                for r in block {
                    m.entry(r.to_lowercase()).or_default().push(doc.clone());
                }
            }
            m
        });
        all.get(&format!("{register_kind}.{name}").to_lowercase()).cloned().unwrap_or_default()
    }

    /// The export methods of the common modules marked `Глобальный` (called without the module's name).
    pub fn global_methods(&self) -> &std::collections::HashSet<String> {
        self.globals.get_or_init(|| {
            let mut out = std::collections::HashSet::new();
            let Ok(rd) = std::fs::read_dir(self.root.join("CommonModules")) else { return out };
            for e in rd.flatten() {
                let p = e.path();
                let (desc, module) = if self.edt {
                    let n = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                    (p.join(format!("{n}.mdo")), p.join("Module.bsl"))
                } else if p.extension().is_some_and(|x| x == "xml") {
                    (p.clone(), p.with_extension("").join("Ext").join("Module.bsl"))
                } else {
                    continue;
                };
                let Ok(d) = std::fs::read_to_string(&desc) else { continue };
                if d.contains("<Global>true</Global>") || d.contains("<global>true</global>") {
                    out.extend(export_names(&std::fs::read_to_string(module).unwrap_or_default()).into_iter().map(|x| x.to_lowercase()));
                }
            }
            out
        })
    }

    pub fn has_common(&self, name: &str) -> bool {
        self.common(name).is_some()
    }
}

/// The description of an object says it is the base configuration's, taken into the extension.
fn is_adopted(desc: &str) -> bool {
    let head: String = desc.chars().take(4000).collect();
    head.contains(">Adopted<")
}

/// `Процедура Имя(...) Экспорт`: the export method names of a module, lowercase.
/// The mark «Устарела.» / «Deprecated.» opening a method description: the text after it.
pub fn deprecation(first_line: &str) -> Option<String> {
    let t = first_line.trim_start_matches('/').trim();
    let low = t.to_lowercase();
    let n = ["устарела", "deprecated", "deprecate"].iter().find(|k| low.starts_with(*k))?.len();
    let rest = &t[n..];
    // a word that only starts so (`УстаревшаяФункция`) is not the mark
    if rest.chars().next().is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    Some(rest.trim_start_matches(['.', ':']).trim().to_string())
}

/// Export methods of a module text whose description starts with «Устарела.» (read as text, without parsing).
pub fn deprecated_exports(text: &str) -> Vec<(String, String)> {
    let low_all = text.to_lowercase();
    if !low_all.contains("устарела") && !low_all.contains("deprecate") {
        return Vec::new();
    }
    let mut out = Vec::new();
    // the first line of the comment block above the current line
    let mut first: Option<&str> = None;
    for line in text.lines() {
        let l = line.trim_start();
        if l.starts_with("//") {
            first.get_or_insert(l);
            continue;
        }
        if l.starts_with('&') {
            continue;
        }
        let low = l.to_lowercase();
        let rest = ["процедура ", "функция ", "procedure ", "function "].iter().find_map(|k| low.strip_prefix(k).map(|_| &l[k.len()..]));
        if let (Some(rest), Some(info)) = (rest, first.and_then(deprecation)) {
            if let Some(open) = rest.find('(') {
                if low.contains(" экспорт") || low.contains(" export") {
                    out.push((rest[..open].trim().to_lowercase(), info));
                }
            }
        }
        first = None;
    }
    out
}

/// The names of all methods of a module text (lowercase), read as text.
pub fn method_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim_start();
        let low = l.to_lowercase();
        let rest = ["процедура ", "функция ", "procedure ", "function "].iter().find_map(|k| low.strip_prefix(k).map(|_| &l[k.len()..]));
        if let Some(open) = rest.and_then(|r| r.find('(').map(|o| (r, o))) {
            out.push(open.0[..open.1].trim().to_lowercase());
        }
    }
    out
}

pub fn export_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let l = line.trim_start();
        let low = l.to_lowercase();
        let rest = ["процедура ", "функция ", "procedure ", "function "].iter().find_map(|k| low.strip_prefix(k).map(|_| &l[k.len()..]));
        let Some(rest) = rest else { continue };
        let Some(open) = rest.find('(') else { continue };
        // the header may go over several lines: what follows its closing `)`
        let mut depth = 0i32;
        let mut tail = None;
        'scan: for (k, part) in std::iter::once(&rest[open..]).chain(lines[i + 1..].iter().copied()).enumerate().take(30) {
            for (j, c) in part.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            tail = Some(part[j + 1..].to_lowercase());
                            break 'scan;
                        }
                    }
                    '/' if part[j..].starts_with("//") => break,
                    _ => {}
                }
            }
            let _ = k;
        }
        let t = tail.unwrap_or_default();
        let t = t.split("//").next().unwrap_or("");
        if t.contains("экспорт") || t.contains("export") {
            out.push(rest[..open].trim().to_lowercase());
        }
    }
    out
}

/// A type of the XML dump (`xs:string`, `cfg:CatalogRef.X`).
pub(crate) fn xml_type(t: &str) -> Option<Ty> {
    let t = t.trim();
    let (ns, n) = t.split_once(':').unwrap_or(("", t));
    Some(match (ns, n) {
        ("xs", "string") => Ty::named("Строка"),
        ("xs", "decimal") => Ty::named("Число"),
        ("xs", "boolean") => Ty::named("Булево"),
        ("xs", "dateTime") => Ty::named("Дата"),
        ("v8", "ValueStorage") => Ty::named("ХранилищеЗначения"),
        ("v8", "UUID") => Ty::named("УникальныйИдентификатор"),
        ("v8", "Null") => Ty::named("Null"),
        ("cfg", x) if x.contains('.') && super::meta::russian_kind(x.split('.').next().unwrap_or("")).is_some() => Ty::named(x),
        _ => return None,
    })
}

/// The text of every `<tag>...</tag>` inside `text`.
pub(crate) fn all<'a>(text: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(&open) {
        let s = at + i;
        let after = &text[s + open.len()..];
        // `<Name>` and `<Name attr>`, not `<NameOther>`
        if !after.starts_with('>') && !after.starts_with(' ') && !after.starts_with('/') {
            at = s + open.len();
            continue;
        }
        let Some(gt) = text[s..].find('>') else { break };
        let body = s + gt + 1;
        if text[s..s + gt].ends_with('/') {
            out.push("");
            at = body;
            continue;
        }
        let Some(e) = text[body..].find(&close) else { break };
        out.push(&text[body..body + e]);
        at = body + e + close.len();
    }
    out
}

pub(crate) fn first<'a>(text: &'a str, tag: &str) -> &'a str {
    all(text, tag).into_iter().next().unwrap_or("").trim()
}

fn types_of(xs: Vec<&str>, conv: impl Fn(&str) -> Option<Ty>) -> TySet {
    let mut s = TySet::default();
    for x in xs {
        match conv(x) {
            Some(t) => s.tys.push(t),
            // a type the check does not read (a defined type, a characteristic): anything
            None => return TySet::any(),
        }
    }
    if s.tys.is_empty() {
        s.any = true;
    }
    s
}

/// The text without the blocks of a tag (the tabular sections: their attributes are not the object's).
fn without(text: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag} "), format!("</{tag}>"));
    let mut out = String::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(&open) {
        out.push_str(&text[at..at + i]);
        match text[at + i..].find(&close) {
            Some(e) => at = at + i + e + close.len(),
            None => return out,
        }
    }
    out.push_str(&text[at..]);
    out
}

fn read_xml(text: &str, o: &mut Obj) {
    let own = without(text, "TabularSection");
    for tag in ["Attribute", "Dimension", "Resource"] {
        for a in all(&own, tag) {
            // the attributes of a tabular section are inside it: only the object's own (first level)
            let name = first(first_props(a), "Name");
            if name.is_empty() {
                continue;
            }
            let ty = types_of(all(first(a, "Type"), "v8:Type"), xml_type);
            o.attrs.entry(name.to_string()).or_insert(ty);
        }
    }
    for t in all(text, "TabularSection") {
        let name = first(first_props(t), "Name");
        if !name.is_empty() {
            let mut cols = BTreeMap::new();
            for a in all(t, "Attribute") {
                let n = first(first_props(a), "Name");
                if !n.is_empty() {
                    cols.insert(n.to_string(), types_of(all(first(a, "Type"), "v8:Type"), xml_type));
                }
            }
            o.tables.push((name.to_string(), cols));
        }
    }
    for v in all(text, "EnumValue") {
        let name = first(first_props(v), "Name");
        if !name.is_empty() {
            o.values.push(name.to_string());
        }
    }
}

fn first_props(text: &str) -> &str {
    all(text, "Properties").into_iter().next().unwrap_or(text)
}

pub(crate) fn mdo_type(t: &str) -> Option<Ty> {
    let t = t.trim();
    Some(match t {
        "String" => Ty::named("Строка"),
        "Number" => Ty::named("Число"),
        "Boolean" => Ty::named("Булево"),
        "Date" => Ty::named("Дата"),
        "ValueStorage" => Ty::named("ХранилищеЗначения"),
        "UUID" => Ty::named("УникальныйИдентификатор"),
        x if x.contains('.') && russian_kind(x.split('.').next().unwrap_or("")).is_some() => Ty::named(x),
        _ => return None,
    })
}

fn read_mdo(text: &str, o: &mut Obj) {
    let own = without(text, "tabularSections");
    for tag in ["attributes", "dimensions", "resources"] {
        for a in all(&own, tag) {
            let name = first(a, "name");
            if name.is_empty() {
                continue;
            }
            let ty = types_of(all(first(a, "type"), "types"), mdo_type);
            o.attrs.entry(name.to_string()).or_insert(ty);
        }
    }
    for t in all(text, "tabularSections") {
        let name = first(t, "name");
        if !name.is_empty() {
            let mut cols = BTreeMap::new();
            for a in all(t, "attributes") {
                let n = first(a, "name");
                if !n.is_empty() {
                    cols.insert(n.to_string(), types_of(all(first(a, "type"), "types"), mdo_type));
                }
            }
            o.tables.push((name.to_string(), cols));
        }
    }
    for v in all(text, "enumValues") {
        let name = first(v, "name");
        if !name.is_empty() {
            o.values.push(name.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_object_of_the_dump() {
        let x = r#"<MetaDataObject><Catalog uuid="1"><Properties><Name>Валюты</Name></Properties><ChildObjects>
<Attribute uuid="2"><Properties><Name>Курс</Name><Type><v8:Type>xs:decimal</v8:Type></Type></Properties></Attribute>
<Attribute uuid="3"><Properties><Name>Основная</Name><Type><v8:Type>cfg:CatalogRef.Валюты</v8:Type></Type></Properties></Attribute>
<TabularSection uuid="4"><Properties><Name>Курсы</Name></Properties><ChildObjects>
<Attribute uuid="5"><Properties><Name>Дата</Name><Type><v8:Type>xs:dateTime</v8:Type></Type></Properties></Attribute>
</ChildObjects></TabularSection></ChildObjects></Catalog></MetaDataObject>"#;
        let mut o = Obj::default();
        read_xml(x, &mut o);
        assert_eq!(o.attrs["Курс"].text(), "Число");
        assert_eq!(o.attrs["Основная"].text(), "СправочникСсылка.Валюты");
        assert_eq!(o.tables.len(), 1);
        assert_eq!(o.tables[0].0, "Курсы");
        assert_eq!(o.tables[0].1["Дата"].text(), "Дата");
        assert!(!o.attrs.contains_key("Дата"), "{:?}", o.attrs.keys());
        assert_eq!(split_type("СправочникСсылка.Валюты").map(|x| (x.1, x.2)), Some((Role::Ref, "Валюты".into())));
        assert_eq!(russian_kind("DocumentObject"), Some("ДокументОбъект"));
        assert_eq!(export_names("Функция А() Экспорт\nПроцедура Б()\nПроцедура В(Х) Экспорт // к\n"), ["а", "в"]);
    }
}
