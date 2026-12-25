//! Handlers named in metadata, as BSL LS checks them: ScheduledJobHandler (scheduled jobs) and
//! MissingEventSubscriptionHandler (event subscriptions) — the common module exists, is a server one, has the
//! method with `Экспорт`; MetadataObjectNameLength — object names up to 80 characters. Reported on the object's
//! own file (XML dump or EDT .mdo). In an extension, what the base configuration may have is not reported.
use super::{FileReport, Issue};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const RULES: &[(&str, &str, &str)] = &[
    ("ScheduledJobHandler", "ERROR", "CRITICAL"),
    ("MissingEventSubscriptionHandler", "ERROR", "BLOCKER"),
    ("MetadataObjectNameLength", "ERROR", "MAJOR"),
    ("ForbiddenMetadataName", "ERROR", "BLOCKER"),
    ("SameMetadataObjectAndChildNames", "ERROR", "CRITICAL"),
    ("DenyIncompleteValues", "CODE_SMELL", "MAJOR"),
    ("SetPermissionsForNewObjects", "VULNERABILITY", "CRITICAL"),
    ("WrongDataPathForFormElements", "ERROR", "CRITICAL"),
];

/// Off unless turned on (as in BSL LS).
pub const OFF: &[&str] = &["DenyIncompleteValues"];

/// Kind folders whose objects have forms, and their Russian names.
const FORM_OWNERS: &[(&str, &str)] = &[
    ("Catalogs", "Справочник"), ("Documents", "Документ"), ("Enums", "Перечисление"), ("DataProcessors", "Обработка"),
    ("Reports", "Отчет"), ("InformationRegisters", "РегистрСведений"), ("AccumulationRegisters", "РегистрНакопления"),
    ("AccountingRegisters", "РегистрБухгалтерии"), ("CalculationRegisters", "РегистрРасчета"),
    ("ChartsOfCharacteristicTypes", "ПланВидовХарактеристик"), ("ChartsOfAccounts", "ПланСчетов"),
    ("ChartsOfCalculationTypes", "ПланВидовРасчета"), ("ExchangePlans", "ПланОбмена"), ("BusinessProcesses", "БизнесПроцесс"),
    ("Tasks", "Задача"), ("DocumentJournals", "ЖурналДокументов"), ("FilterCriteria", "КритерийОтбора"),
    ("SettingsStorages", "ХранилищеНастроек"), ("Constants", "Константа"),
];

/// `<InputField name="Поле" …><DataPath>~Путь</DataPath>`: elements whose data path is broken (1C marks a
/// path to a missing attribute with `~`), with the line.
fn broken_paths(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    for (i, _) in text.match_indices("<DataPath>~") {
        let before = &text[..i];
        let name = before.rfind(" name=\"").map(|p| {
            let rest = &before[p + 7..];
            rest[..rest.find('"').unwrap_or(0)].to_string()
        });
        if let Some(n) = name {
            out.push((n, before.matches('\n').count()));
        }
    }
    out
}

/// Kinds checked by ForbiddenMetadataName (and, where the flag says so, SameMetadataObjectAndChildNames):
/// folder, Russian name, has children of its own name rule.
const DATA_KINDS: &[(&str, &str, bool)] = &[
    ("Catalogs", "Справочник", true),
    ("Documents", "Документ", true),
    ("Enums", "Перечисление", false),
    ("ChartsOfCharacteristicTypes", "ПланВидовХарактеристик", true),
    ("ChartsOfAccounts", "ПланСчетов", true),
    ("ChartsOfCalculationTypes", "ПланВидовРасчета", true),
    ("ExchangePlans", "ПланОбмена", true),
    ("BusinessProcesses", "БизнесПроцесс", true),
    ("Tasks", "Задача", true),
    ("InformationRegisters", "РегистрСведений", true),
    ("AccumulationRegisters", "РегистрНакопления", true),
    ("AccountingRegisters", "РегистрБухгалтерии", true),
    ("CalculationRegisters", "РегистрРасчета", true),
    ("Constants", "Константа", false),
    ("DocumentJournals", "ЖурналДокументов", false),
    ("FilterCriteria", "КритерийОтбора", false),
];

const FORBIDDEN: &[&str] = &[
    "AccountingRegister", "AccountingRegisters", "AccumulationRegister", "AccumulationRegisters", "BusinessProcess",
    "BusinessProcesses", "CalculationRegister", "CalculationRegisters", "Catalog", "Catalogs", "ChartOfAccounts",
    "ChartOfCalculationTypes", "ChartOfCharacteristicTypes", "ChartsOfAccounts", "ChartsOfCalculationTypes",
    "ChartsOfCharacteristicTypes", "Constant", "Constants", "Document", "DocumentJournal", "DocumentJournals", "Documents",
    "Enum", "Enums", "ExchangePlan", "ExchangePlans", "FilterCriteria", "FilterCriterion", "InformationRegister",
    "InformationRegisters", "Task", "Tasks", "БизнесПроцесс", "БизнесПроцессы", "Документ", "Документы", "ЖурналДокументов",
    "ЖурналыДокументов", "Задача", "Задачи", "Константа", "Константы", "КритерииОтбора", "КритерийОтбора", "Перечисление",
    "Перечисления", "ПланВидовРасчета", "ПланВидовХарактеристик", "ПланОбмена", "ПланСчетов", "ПланыВидовРасчета",
    "ПланыВидовХарактеристик", "ПланыОбмена", "ПланыСчетов", "РегистрБухгалтерии", "РегистрНакопления", "РегистрРасчета",
    "РегистрСведений", "РегистрыБухгалтерии", "РегистрыНакопления", "РегистрыРасчета", "РегистрыСведений", "Справочник",
    "Справочники",
];

/// A named part of an object file: the object itself (kind ""), its attributes, dimensions, resources and
/// tabular sections (kind as in the dump), with the tabular section it is in; and the line of its name.
struct Part {
    kind: &'static str,
    name: String,
    table: Option<String>,
    line: usize,
    /// A dimension with «Запрет незаполненных значений».
    deny: bool,
}

fn child_kind(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "Attribute" | "attributes" => "Attribute",
        "Dimension" | "dimensions" => "Dimension",
        "Resource" | "resources" => "Resource",
        "TabularSection" | "tabularSections" => "TabularSection",
        _ => return None,
    })
}

fn ru_kind(k: &str) -> &'static str {
    match k {
        "Attribute" => "Реквизит",
        "Dimension" => "Измерение",
        "Resource" => "Ресурс",
        _ => "ТабличнаяЧасть",
    }
}

/// The names in an object file (XML dump: `<X><Properties><Name>`; EDT: `<x><name>`).
fn parts(text: &str, edt: bool) -> Vec<Part> {
    let tag = crate::re!(r"<(/?)([A-Za-z][\w:.-]*)[^>]*?(/?)>");
    // frames: tag, the name given to it
    let mut stack: Vec<(String, Option<String>)> = Vec::new();
    let mut out = Vec::new();
    let mut last = 0;
    for c in tag.captures_iter(text) {
        let m = c.get(0).unwrap();
        let (close, name, empty) = (&c[1] == "/", c[2].to_string(), &c[3] == "/");
        if close {
            // the text of a name element
            if name.eq_ignore_ascii_case("name") && stack.last().is_some_and(|f| f.0 == name) {
                let value = text[last..m.start()].trim().to_string();
                let n = stack.len();
                let owner = if !edt && n >= 3 && stack[n - 2].0 == "Properties" { Some(n - 3) } else if edt && n >= 2 { Some(n - 2) } else { None };
                if let Some(o) = owner.filter(|o| stack[*o].1.is_none()) {
                    stack[o].1 = Some(value.clone());
                    let line = text[..m.start()].matches('\n').count();
                    // the object itself: the root element (EDT) or the one under MetaDataObject (dump)
                    let root = if edt { o == 0 } else { o == 1 };
                    if root {
                        out.push(Part { kind: "", name: value, table: None, line, deny: false });
                    } else if let Some(k) = child_kind(&stack[o].0) {
                        let table = stack[..o].iter().rev().find(|f| child_kind(&f.0) == Some("TabularSection")).and_then(|f| f.1.clone());
                        out.push(Part { kind: k, name: value, table, line, deny: false });
                    }
                }
            }
            if (name == "DenyIncompleteValues" || name == "denyIncompleteValues")
                && text[last..m.start()].trim() == "true"
                && stack.iter().any(|f| child_kind(&f.0) == Some("Dimension"))
            {
                if let Some(p) = out.iter_mut().rev().find(|p| p.kind == "Dimension") {
                    p.deny = true;
                }
            }
            if let Some(i) = stack.iter().rposition(|f| f.0 == name) {
                stack.truncate(i);
            }
        } else if !empty && !name.starts_with('?') {
            stack.push((name, None));
        }
        last = m.end();
    }
    out
}

pub fn name(key: &str) -> &'static str {
    match key {
        "ScheduledJobHandler" => "Обработчик регламентного задания",
        "MissingEventSubscriptionHandler" => "Отсутствует обработчик подписки на событие",
        "MetadataObjectNameLength" => "Имена объектов метаданных не должны превышать допустимой длины наименования",
        "ForbiddenMetadataName" => "Объекту метаданных присвоено запрещенное имя",
        "SameMetadataObjectAndChildNames" => "Совпадает имя объекта метаданного и его дочернего",
        "DenyIncompleteValues" => "Запрет незаполненных значений у измерений регистров",
        "SetPermissionsForNewObjects" => "Флажок «Устанавливать права для новых объектов» должен быть установлен только у роли ПолныеПрава",
        "WrongDataPathForFormElements" => "У полей формы не указан путь к данным",
        _ => "",
    }
}

fn on(key: &str) -> bool {
    super::enabled_any([key]) && bsl_check::settings::on(key, !OFF.contains(&key))
}

/// A property of an object file: `<MethodName>` in a dump, `<methodName>` in EDT.
fn prop(text: &str, name: &str) -> Option<String> {
    let mut lower = name.to_string();
    lower[..1].make_ascii_lowercase();
    [name, lower.as_str()].iter().find_map(|n| {
        let open = format!("<{n}>");
        let i = text.find(&open)? + open.len();
        let j = text[i..].find('<')?;
        Some(text[i..i + j].trim().to_string())
    })
}

fn line_of(text: &str, tag: &str) -> usize {
    let mut lower = tag.to_string();
    lower[..1].make_ascii_lowercase();
    [format!("<{tag}>"), format!("<{lower}>")].iter().find_map(|t| text.find(t.as_str())).map_or(0, |p| text[..p].matches('\n').count())
}

struct Module {
    server: bool,
    /// Adopted from the base configuration, or protected: methods are not known.
    adopted: bool,
    /// lower name → export
    methods: BTreeMap<String, (String, bool, usize, bool)>,
}

/// A common module: its flags and methods (name, export, parameters, has a body).
fn common(root: &Path, edt: bool, name: &str) -> Option<Module> {
    let desc = if edt { root.join("CommonModules").join(name).join(format!("{name}.mdo")) } else { root.join("CommonModules").join(format!("{name}.xml")) };
    let d = std::fs::read_to_string(desc).ok()?;
    let file = if edt { root.join("CommonModules").join(name).join("Module.bsl") } else { root.join("CommonModules").join(name).join("Ext").join("Module.bsl") };
    let text = String::from_utf8_lossy(&std::fs::read(file).unwrap_or_default()).into_owned();
    // a password-protected module: its methods are not known, so they are not checked
    let protected = bsl_check::rules::is_protected(&text);
    let m = bsl_check::Module::parse("", if protected { "" } else { &text });
    let methods = m
        .methods()
        .into_iter()
        .map(|f| {
            let n = m.src(f.name()).to_string();
            (n.to_lowercase(), (n, f.is_export(), f.params().len(), !f.body().is_empty()))
        })
        .collect();
    Some(Module {
        server: prop(&d, "Server").as_deref() == Some("true"),
        adopted: protected || prop(&d, "ObjectBelonging").as_deref() == Some("Adopted"),
        methods,
    })
}

/// The object files of a kind folder.
fn objects(root: &Path, edt: bool, dir: &str) -> Vec<(String, PathBuf)> {
    let Ok(rd) = std::fs::read_dir(root.join(dir)) else { return vec![] };
    let mut v: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let n = p.file_stem()?.to_string_lossy().to_string();
            if edt {
                let f = p.join(format!("{n}.mdo"));
                f.is_file().then_some((n, f))
            } else {
                (p.extension()? == "xml").then_some((n, p))
            }
        })
        .collect();
    v.sort();
    v
}

fn issue(key: &'static str, line: usize, message: String) -> Issue {
    Issue { key, line, col: 0, end_line: line, end_col: 0, message, bsl_ls: None, related: vec![] }
}

pub fn check(root: &Path, edt: bool, extension: bool, kind_dirs: &[String]) -> Vec<FileReport> {
    let mut out: BTreeMap<PathBuf, Vec<Issue>> = BTreeMap::new();
    // `CommonModule.Имя.Метод`: the module and the method
    let split = |h: &str| -> Option<(String, String)> {
        let mut p = h.splitn(3, '.');
        let (k, module, method) = (p.next()?, p.next()?, p.next().unwrap_or(""));
        (k == "CommonModule" || k == "ОбщийМодуль").then(|| (module.to_string(), method.to_string()))
    };
    if on("ScheduledJobHandler") {
        let mut used: BTreeMap<String, Vec<(String, PathBuf, usize)>> = BTreeMap::new();
        for (job, file) in objects(root, edt, "ScheduledJobs") {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let line = line_of(&text, "MethodName");
            let handler = prop(&text, "MethodName").unwrap_or_default();
            let mut add = |msg: String| out.entry(file.clone()).or_default().push(issue("ScheduledJobHandler", line, msg));
            let Some((module, method)) = split(&handler).filter(|(_, m)| !m.is_empty()) else {
                add(format!("Укажите существующий обработчик вместо несуществующего \"\" у регламентного задания \"{job}\""));
                continue;
            };
            let full = format!("{module}.{method}");
            let Some(cm) = common(root, edt, &module) else {
                if !extension {
                    add(format!("Создайте общий модуль \"{module}\" или исправьте некорректный обработчик регламентного задания \"{job}\""));
                }
                continue;
            };
            if !cm.server && !cm.adopted {
                add(format!("Установите флаг \"Сервер\" общему модулю \"{module}\" или исправьте некорректный обработчик регламентного задания \"{job}\""));
                continue;
            }
            used.entry(full.to_lowercase()).or_default().push((job.clone(), file.clone(), line));
            match cm.methods.get(&method.to_lowercase()) {
                None if !cm.adopted => add(format!("Укажите существующий обработчик вместо несуществующего \"{full}\" у регламентного задания \"{job}\"")),
                None => {}
                Some((_, export, params, body)) => {
                    if !export {
                        add(format!("Добавьте \"Экспорт\" методу \"{full}\" или исправьте некорректный обработчик регламентного задания \"{job}\""));
                    }
                    if prop(&text, "Predefined").as_deref() == Some("true") && *params > 0 {
                        add(format!("Исправьте некорректный обработчик \"{full}\" предопределенного регламентного задания \"{job}\" - у метода не должно быть параметров"));
                    }
                    if !body {
                        add(format!("Добавьте код в тело обработчика \"{full}\" регламентного задания \"{job}\""));
                    }
                }
            }
        }
        for (_, jobs) in used.into_iter().filter(|(_, j)| j.len() > 1) {
            let names: Vec<&str> = jobs.iter().map(|j| j.0.as_str()).collect();
            let text = std::fs::read_to_string(&jobs[0].1).unwrap_or_default();
            let full = prop(&text, "MethodName").and_then(|h| split(&h)).map(|(a, b)| format!("{a}.{b}")).unwrap_or_default();
            out.entry(jobs[0].1.clone()).or_default().push(issue(
                "ScheduledJobHandler",
                jobs[0].2,
                format!("Исправьте дубли использования одного обработчика \"{full}\" в разных регламентных заданиях. Задания: \"{}\"", names.join(", ")),
            ));
        }
    }
    if on("MissingEventSubscriptionHandler") {
        for (sub, file) in objects(root, edt, "EventSubscriptions") {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let line = line_of(&text, "Handler");
            let handler = prop(&text, "Handler").unwrap_or_default();
            let mut add = |msg: String| out.entry(file.clone()).or_default().push(issue("MissingEventSubscriptionHandler", line, msg));
            if handler.is_empty() {
                add(format!("Заполните обработчик подписки на событие \"{sub}\""));
                continue;
            }
            let Some((module, method)) = split(&handler).filter(|(_, m)| !m.is_empty()) else {
                add(format!("Исправьте некорректный обработчик \"{handler}\" у подписки на событие \"{sub}\""));
                continue;
            };
            let Some(cm) = common(root, edt, &module) else {
                if !extension {
                    add(format!("Создайте модуль \"{module}\" или исправьте некорректный обработчик подписки на событие \"{sub}\""));
                }
                continue;
            };
            if !cm.server && !cm.adopted {
                add(format!("Добавьте \"Сервер\" модулю \"{module}\" или исправьте некорректный обработчик подписки на событие \"{sub}\""));
            }
            match cm.methods.get(&method.to_lowercase()) {
                None if !cm.adopted => add(format!("Создайте процедуру \"{module}.{method}\" или исправьте некорректный обработчик подписки на событие \"{sub}\"")),
                Some((_, false, _, _)) => add(format!("Добавьте \"Экспорт\" процедуре \"{module}.{method}\"  или исправьте некорректный обработчик подписки на событие \"{sub}\"")),
                _ => {}
            }
        }
    }
    if on("MetadataObjectNameLength") {
        let max = bsl_check::settings::int("MetadataObjectNameLength", "maxMetadataObjectNameLength", 80);
        for dir in kind_dirs {
            for (name, file) in objects(root, edt, dir) {
                if name.chars().count() > max {
                    let text = std::fs::read_to_string(&file).unwrap_or_default();
                    out.entry(file).or_default().push(issue(
                        "MetadataObjectNameLength",
                        line_of(&text, "Name"),
                        format!("Переименуйте объект конфигурации `{dir}.{name}` так, чтобы длина наименования была меньше {max}"),
                    ));
                }
            }
        }
    }
    let forbidden = on("ForbiddenMetadataName");
    let same = on("SameMetadataObjectAndChildNames");
    if forbidden || same {
        for (dir, ru, children) in DATA_KINDS {
            for (_, file) in objects(root, edt, dir) {
                let Ok(text) = std::fs::read_to_string(&file) else { continue };
                let ps = parts(&text, edt);
                let Some(obj) = ps.iter().find(|p| p.kind.is_empty()) else { continue };
                let oref = format!("{ru}.{}", obj.name);
                let r = |p: &Part| match &p.table {
                    Some(t) => format!("{oref}.ТабличнаяЧасть.{t}.{}.{}", ru_kind(p.kind), p.name),
                    None if p.kind.is_empty() => oref.clone(),
                    None => format!("{oref}.{}.{}", ru_kind(p.kind), p.name),
                };
                for p in &ps {
                    if forbidden && p.table.is_none() && FORBIDDEN.iter().any(|f| f.to_lowercase() == p.name.to_lowercase()) {
                        out.entry(file.clone()).or_default().push(issue("ForbiddenMetadataName", p.line, format!("Запрещено использовать имя `{}` для `{}`", p.name, r(p))));
                    }
                    if same && *children && p.kind != "TabularSection" && !p.kind.is_empty() {
                        let parent = p.table.as_deref().unwrap_or(&obj.name);
                        if parent.to_lowercase() == p.name.to_lowercase() {
                            out.entry(file.clone()).or_default().push(issue("SameMetadataObjectAndChildNames", p.line, format!("Измените имя `{}`, чтобы оно не совпадало с родительским `{parent}`", r(p))));
                        }
                    }
                }
            }
        }
    }
    if on("DenyIncompleteValues") {
        for (dir, ru) in [("InformationRegisters", "РегистрСведений"), ("AccumulationRegisters", "РегистрНакопления"), ("AccountingRegisters", "РегистрБухгалтерии"), ("CalculationRegisters", "РегистрРасчета")] {
            for (name, file) in objects(root, edt, dir) {
                let Ok(text) = std::fs::read_to_string(&file) else { continue };
                for p in parts(&text, edt).into_iter().filter(|p| p.kind == "Dimension" && !p.deny) {
                    out.entry(file.clone()).or_default().push(issue(
                        "DenyIncompleteValues",
                        p.line,
                        format!("Не указан флаг \"Запрет незаполненных значений\" у измерения \"{}\" метаданного \"{ru}.{name}\"", p.name),
                    ));
                }
            }
        }
    }
    if on("SetPermissionsForNewObjects") {
        let full = bsl_check::settings::current()
            .param("SetPermissionsForNewObjects", "namesFullAccessRole")
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "FullAccess,ПолныеПрава".into());
        let full: Vec<&str> = full.split(',').map(str::trim).collect();
        if let Ok(rd) = std::fs::read_dir(root.join("Roles")) {
            let mut roles: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            roles.sort();
            for dir in roles {
                let name = dir.file_name().unwrap().to_string_lossy().to_string();
                let file = if edt { dir.join("Rights.rights") } else { dir.join("Ext").join("Rights.xml") };
                let Ok(text) = std::fs::read_to_string(&file) else { continue };
                if text.contains("<setForNewObjects>true</setForNewObjects>") && !full.contains(&name.as_str()) {
                    let line = line_of(&text, "setForNewObjects");
                    out.entry(file).or_default().push(issue("SetPermissionsForNewObjects", line, format!("У роли \"{name}\" установлен флажок «Устанавливать права для новых объектов»")));
                }
            }
        }
    }
    if on("WrongDataPathForFormElements") && !edt {
        let mut forms: Vec<(String, PathBuf)> = Vec::new();
        for (dir, ru) in FORM_OWNERS {
            let Ok(rd) = std::fs::read_dir(root.join(dir)) else { continue };
            for o in rd.flatten().filter(|e| e.path().is_dir()) {
                let Ok(fs) = std::fs::read_dir(o.path().join("Forms")) else { continue };
                for f in fs.flatten().filter(|e| e.path().is_dir()) {
                    let r = format!("{ru}.{}.Форма.{}", o.file_name().to_string_lossy(), f.file_name().to_string_lossy());
                    forms.push((r, f.path().join("Ext").join("Form.xml")));
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(root.join("CommonForms")) {
            for f in rd.flatten().filter(|e| e.path().is_dir()) {
                forms.push((format!("ОбщаяФорма.{}", f.file_name().to_string_lossy()), f.path().join("Ext").join("Form.xml")));
            }
        }
        forms.sort();
        for (r, file) in forms {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            for (el, line) in broken_paths(&text) {
                out.entry(file.clone()).or_default().push(issue("WrongDataPathForFormElements", line, format!("Не указан путь к данным у реквизита формы \"{el}\". Форма \"{r}\".")));
            }
        }
    }
    out.into_iter().map(|(path, issues)| FileReport { path, issues, methods: vec![] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_in_object_files() {
        let dump = "<MetaDataObject><Catalog uuid=\"1\"><Properties><Name>Товары</Name></Properties>\n<ChildObjects>\n<Attribute uuid=\"2\"><Properties><Name>Товары</Name></Properties></Attribute>\n<Attribute uuid=\"3\"><Properties><Name>Документ</Name></Properties></Attribute>\n<TabularSection uuid=\"4\"><Properties><Name>Состав</Name></Properties><ChildObjects>\n<Attribute uuid=\"5\"><Properties><Name>Состав</Name></Properties></Attribute></ChildObjects></TabularSection></ChildObjects></Catalog></MetaDataObject>";
        let p: Vec<(&str, String, Option<String>, usize)> = parts(dump, false).into_iter().map(|p| (p.kind, p.name, p.table, p.line)).collect();
        assert_eq!(
            p,
            vec![
                ("", "Товары".into(), None, 0),
                ("Attribute", "Товары".into(), None, 2),
                ("Attribute", "Документ".into(), None, 3),
                ("TabularSection", "Состав".into(), None, 4),
                ("Attribute", "Состав".into(), Some("Состав".into()), 5),
            ]
        );
        let edt = "<mdclass:Catalog uuid=\"1\">\n<name>Catalog</name>\n<attributes uuid=\"2\">\n<name>А</name>\n<type><types>String</types></type>\n</attributes>\n<tabularSections uuid=\"3\">\n<name>Т</name>\n<attributes uuid=\"4\">\n<name>Т</name>\n</attributes>\n</tabularSections>\n</mdclass:Catalog>";
        let p: Vec<(&str, String, Option<String>)> = parts(edt, true).into_iter().map(|p| (p.kind, p.name, p.table)).collect();
        assert_eq!(p, vec![("", "Catalog".into(), None), ("Attribute", "А".into(), None), ("TabularSection", "Т".into(), None), ("Attribute", "Т".into(), Some("Т".into()))]);
        // as files of a configuration
        let d = std::env::temp_dir().join(format!("edtconv-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Catalogs")).unwrap();
        std::fs::write(d.join("Catalogs/Товары.xml"), dump).unwrap();
        let msgs: Vec<String> = check(&d, false, false, &[]).into_iter().flat_map(|f| f.issues).map(|i| format!("{} {}", i.key, i.message)).collect();
        assert_eq!(
            msgs,
            vec![
                "SameMetadataObjectAndChildNames Измените имя `Справочник.Товары.Реквизит.Товары`, чтобы оно не совпадало с родительским `Товары`",
                "ForbiddenMetadataName Запрещено использовать имя `Документ` для `Справочник.Товары.Реквизит.Документ`",
                "SameMetadataObjectAndChildNames Измените имя `Справочник.Товары.ТабличнаяЧасть.Состав.Реквизит.Состав`, чтобы оно не совпадало с родительским `Состав`",
            ]
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn registers_roles_forms() {
        let d = std::env::temp_dir().join(format!("edtconv-rrf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for dir in ["InformationRegisters", "Roles/Пользователь/Ext", "Roles/ПолныеПрава/Ext", "Catalogs/Т/Forms/ФормаЭлемента/Ext", "CommonForms/Общая/Ext"] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
        }
        let w = |p: &str, t: &str| std::fs::write(d.join(p), t).unwrap();
        w(
            "InformationRegisters/Р.xml",
            "<MetaDataObject><InformationRegister><Properties><Name>Р</Name></Properties><ChildObjects>\n<Dimension><Properties><Name>А</Name><DenyIncompleteValues>true</DenyIncompleteValues></Properties></Dimension>\n<Dimension><Properties><Name>Б</Name><DenyIncompleteValues>false</DenyIncompleteValues></Properties></Dimension>\n<Resource><Properties><Name>В</Name></Properties></Resource></ChildObjects></InformationRegister></MetaDataObject>",
        );
        let rights = |v: bool| format!("<Rights>\n<setForNewObjects>{v}</setForNewObjects>\n</Rights>");
        w("Roles/Пользователь/Ext/Rights.xml", &rights(true));
        w("Roles/ПолныеПрава/Ext/Rights.xml", &rights(true));
        w("Catalogs/Т/Forms/ФормаЭлемента/Ext/Form.xml", "<Form>\n<InputField name=\"Поле\" id=\"1\">\n<DataPath>~Объект.Нет</DataPath>\n</InputField>\n<InputField name=\"Есть\" id=\"2\">\n<DataPath>Объект.Есть</DataPath>\n</InputField>\n</Form>");
        w("CommonForms/Общая/Ext/Form.xml", "<Form><LabelField name=\"Надпись\" id=\"1\"><DataPath>~Список.Х</DataPath></LabelField></Form>");
        bsl_check::settings::set(bsl_check::settings::Settings::from_json(r#"{"diagnostics":{"parameters":{"DenyIncompleteValues":true}}}"#).unwrap());
        let r = check(&d, false, false, &[]);
        bsl_check::settings::set(bsl_check::settings::Settings::default());
        let msgs: Vec<String> = r.into_iter().flat_map(|f| f.issues).map(|i| format!("{} {} {}", i.key, i.line, i.message)).collect();
        assert_eq!(
            msgs,
            vec![
                "WrongDataPathForFormElements 2 Не указан путь к данным у реквизита формы \"Поле\". Форма \"Справочник.Т.Форма.ФормаЭлемента\".",
                "WrongDataPathForFormElements 0 Не указан путь к данным у реквизита формы \"Надпись\". Форма \"ОбщаяФорма.Общая\".",
                "DenyIncompleteValues 2 Не указан флаг \"Запрет незаполненных значений\" у измерения \"Б\" метаданного \"РегистрСведений.Р\"",
                "SetPermissionsForNewObjects 1 У роли \"Пользователь\" установлен флажок «Устанавливать права для новых объектов»",
            ]
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn scheduled_jobs_and_subscriptions() {
        let d = std::env::temp_dir().join(format!("edtconv-handlers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for dir in ["ScheduledJobs", "EventSubscriptions", "CommonModules/Сервер/Ext", "CommonModules/Клиент/Ext"] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
        }
        let w = |p: &str, t: &str| std::fs::write(d.join(p), t).unwrap();
        w("CommonModules/Сервер.xml", "<MetaDataObject><CommonModule><Properties><Name>Сервер</Name><Server>true</Server></Properties></CommonModule></MetaDataObject>");
        w("CommonModules/Клиент.xml", "<MetaDataObject><CommonModule><Properties><Name>Клиент</Name><Server>false</Server></Properties></CommonModule></MetaDataObject>");
        w(
            "CommonModules/Сервер/Ext/Module.bsl",
            "Процедура Задание() Экспорт\n\tА = 1;\nКонецПроцедуры\nПроцедура СПараметром(П) Экспорт\n\tА = 1;\nКонецПроцедуры\nПроцедура Пустая() Экспорт\nКонецПроцедуры\nПроцедура Закрытая(Источник, Отказ)\n\tА = 1;\nКонецПроцедуры\n",
        );
        w("CommonModules/Клиент/Ext/Module.bsl", "Процедура Задание() Экспорт\n\tА = 1;\nКонецПроцедуры\n");
        let job = |n: &str, h: &str, pre: bool| {
            w(&format!("ScheduledJobs/{n}.xml"), &format!("<MetaDataObject><ScheduledJob><Properties><Name>{n}</Name>\n<MethodName>{h}</MethodName>\n<Predefined>{pre}</Predefined></Properties></ScheduledJob></MetaDataObject>"))
        };
        job("А", "CommonModule.Сервер.Задание", false);
        job("Б", "CommonModule.Сервер.Задание", false);
        job("В", "CommonModule.Сервер.СПараметром", true);
        job("Г", "CommonModule.Сервер.Пустая", false);
        job("Д", "CommonModule.Клиент.Задание", false);
        job("Е", "CommonModule.Нет.Задание", false);
        job("Ж", "CommonModule.Сервер.НетМетода", false);
        let sub = |n: &str, h: &str| w(&format!("EventSubscriptions/{n}.xml"), &format!("<MetaDataObject><EventSubscription><Properties><Name>{n}</Name>\n<Handler>{h}</Handler></Properties></EventSubscription></MetaDataObject>"));
        sub("П1", "CommonModule.Сервер.Задание");
        sub("П2", "CommonModule.Сервер.Закрытая");
        sub("П3", "");
        sub("П4", "CommonModule.Клиент.Задание");
        let r = check(&d, false, false, &[]);
        let msgs: Vec<String> = r.iter().flat_map(|f| f.issues.iter().map(|i| format!("{} {}", i.key, i.message))).collect();
        let has = |s: &str| msgs.iter().filter(|m| m.contains(s)).count();
        assert_eq!(has("дубли использования одного обработчика \"Сервер.Задание\""), 1, "{msgs:#?}");
        assert_eq!(has("у метода не должно быть параметров"), 1, "{msgs:#?}");
        assert_eq!(has("Добавьте код в тело обработчика \"Сервер.Пустая\""), 1, "{msgs:#?}");
        assert_eq!(has("Установите флаг \"Сервер\" общему модулю \"Клиент\""), 1, "{msgs:#?}");
        assert_eq!(has("Создайте общий модуль \"Нет\""), 1, "{msgs:#?}");
        assert_eq!(has("несуществующего \"Сервер.НетМетода\""), 1, "{msgs:#?}");
        assert_eq!(has("Добавьте \"Экспорт\" процедуре \"Сервер.Закрытая\""), 1, "{msgs:#?}");
        assert_eq!(has("Заполните обработчик подписки на событие \"П3\""), 1, "{msgs:#?}");
        assert_eq!(has("Добавьте \"Сервер\" модулю \"Клиент\""), 1, "{msgs:#?}");
        assert_eq!(msgs.len(), 9, "{msgs:#?}");
        // in an extension a module of the base configuration is not known
        let r = check(&d, false, true, &[]);
        assert!(!r.iter().flat_map(|f| &f.issues).any(|i| i.message.contains("Создайте общий модуль")));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
