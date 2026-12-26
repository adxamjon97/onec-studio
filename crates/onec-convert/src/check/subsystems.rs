//! The subsystems of the checked configuration for the check report (`--report`): which subsystems hold the
//! object of each module. From an XML dump (`Subsystems/X.xml`, nested `Subsystems/X/Subsystems/Y.xml`) or an
//! EDT project (`src/Subsystems/X/X.mdo`, nested `src/Subsystems/X/Subsystems/Y/Y.mdo`) and their content
//! (`Catalog.Товары`). A content item given by UUID (some dumps) is resolved by the `uuid` of the top-level
//! object descriptions; one that names no object of the dump stays out.
//!
//! Self-contained on purpose: onec-1cd has a similar reader, but edtconv does not depend on it (SQLite).

use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The folders of objects that can be in a subsystem and have modules (or descriptions the check looks at):
/// folder of the dump and the EDT project, the type in subsystem content.
const FOLDERS: &[(&str, &str)] = &[
    ("CommonModules", "CommonModule"),
    ("CommonForms", "CommonForm"),
    ("CommonCommands", "CommonCommand"),
    ("CommandGroups", "CommandGroup"),
    ("SessionParameters", "SessionParameter"),
    ("Roles", "Role"),
    ("CommonAttributes", "CommonAttribute"),
    ("CommonTemplates", "CommonTemplate"),
    ("CommonPictures", "CommonPicture"),
    ("ExchangePlans", "ExchangePlan"),
    ("FilterCriteria", "FilterCriterion"),
    ("EventSubscriptions", "EventSubscription"),
    ("ScheduledJobs", "ScheduledJob"),
    ("FunctionalOptions", "FunctionalOption"),
    ("DefinedTypes", "DefinedType"),
    ("SettingsStorages", "SettingsStorage"),
    ("XDTOPackages", "XDTOPackage"),
    ("WebServices", "WebService"),
    ("HTTPServices", "HTTPService"),
    ("WSReferences", "WSReference"),
    ("IntegrationServices", "IntegrationService"),
    ("Bots", "Bot"),
    ("Constants", "Constant"),
    ("Catalogs", "Catalog"),
    ("Documents", "Document"),
    ("DocumentNumerators", "DocumentNumerator"),
    ("Sequences", "Sequence"),
    ("DocumentJournals", "DocumentJournal"),
    ("Enums", "Enum"),
    ("Reports", "Report"),
    ("DataProcessors", "DataProcessor"),
    ("ChartsOfCharacteristicTypes", "ChartOfCharacteristicTypes"),
    ("ChartsOfAccounts", "ChartOfAccounts"),
    ("ChartsOfCalculationTypes", "ChartOfCalculationTypes"),
    ("InformationRegisters", "InformationRegister"),
    ("AccumulationRegisters", "AccumulationRegister"),
    ("AccountingRegisters", "AccountingRegister"),
    ("CalculationRegisters", "CalculationRegister"),
    ("BusinessProcesses", "BusinessProcess"),
    ("Tasks", "Task"),
    ("ExternalDataSources", "ExternalDataSource"),
];

static XML_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<xr:Item[^>]*>([^<]+)</xr:Item>").unwrap());
static MDO_ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<content>([^<]+)</content>").unwrap());
static OBJ_UUID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<(\w+) uuid="([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})""#).unwrap());

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

/// The subsystems of a configuration and the objects they hold directly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Subsystems {
    /// Full names, parents before their children: `Продажи`, `Продажи.Розница`.
    pub names: Vec<String>,
    /// `Catalog.Товары` → the subsystems (indexes into `names`) that list it, ascending.
    pub of_object: HashMap<String, Vec<u32>>,
    /// UUID content items that name no object of the dump.
    pub unresolved: usize,
}

impl Subsystems {
    /// The subsystems of the configuration in `input` (its root folder: an XML dump or an EDT project).
    /// None for a single module, a plain folder or a configuration without subsystems.
    pub fn load(input: &Path) -> Option<Subsystems> {
        let root = source_root(input)?;
        let mut raw: Vec<(String, Vec<String>)> = Vec::new();
        walk(&root.join("Subsystems"), "", 0, &mut raw);
        if raw.is_empty() {
            return None;
        }
        let uuids = if raw.iter().any(|(_, c)| c.iter().any(|x| is_uuid(x))) { object_uuids(&root) } else { HashMap::new() };
        let mut s = Subsystems::default();
        for (i, (name, content)) in raw.into_iter().enumerate() {
            s.names.push(name);
            for item in content {
                let key = if is_uuid(&item) {
                    match uuids.get(&item.to_ascii_lowercase()) {
                        Some(k) => k.clone(),
                        None => {
                            s.unresolved += 1;
                            continue;
                        }
                    }
                } else {
                    item
                };
                let v = s.of_object.entry(key).or_default();
                if v.last() != Some(&(i as u32)) {
                    v.push(i as u32);
                }
            }
        }
        Some(s)
    }

    /// The subsystems of the object of a file under the root (`Catalogs/Товары/Ext/ObjectModule.bsl`).
    pub fn of_path(&self, rel: &Path) -> &[u32] {
        object_of(rel).and_then(|k| self.of_object.get(&k)).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// The folder holding `Subsystems`: the folder itself (XML dump, `Configuration.xml`) or its `src` (EDT).
fn source_root(input: &Path) -> Option<PathBuf> {
    if !input.is_dir() {
        return None;
    }
    if input.join("Configuration.xml").is_file() {
        return Some(input.to_path_buf());
    }
    let src = input.join("src");
    if src.join("Configuration").is_dir() {
        return Some(src);
    }
    None
}

/// Depth first, parents before children: (full name, content items).
fn walk(dir: &Path, base: &str, depth: usize, out: &mut Vec<(String, Vec<String>)>) {
    if depth > 16 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let stem = p.file_stem()?.to_string_lossy().to_string();
            (!stem.starts_with('.') && (p.is_dir() || p.extension().is_some_and(|x| x == "xml"))).then_some(stem)
        })
        .collect();
    names.sort();
    names.dedup();
    for name in names {
        let xml = dir.join(format!("{name}.xml"));
        let mdo = dir.join(&name).join(format!("{name}.mdo"));
        let (text, re) = if xml.is_file() {
            (std::fs::read_to_string(&xml).unwrap_or_default(), &*XML_ITEM)
        } else if mdo.is_file() {
            (std::fs::read_to_string(&mdo).unwrap_or_default(), &*MDO_ITEM)
        } else {
            continue;
        };
        let full = if base.is_empty() { name.clone() } else { format!("{base}.{name}") };
        out.push((full.clone(), re.captures_iter(&text).map(|c| c[1].trim().to_string()).collect()));
        walk(&dir.join(&name).join("Subsystems"), &full, depth + 1, out);
    }
}

/// `uuid` (lower case) → `Catalog.Товары`, from the head of each top-level description of an XML dump.
fn object_uuids(root: &Path) -> HashMap<String, String> {
    use std::io::Read;
    let mut out = HashMap::new();
    for (folder, kind) in FOLDERS {
        let Ok(rd) = std::fs::read_dir(root.join(folder)) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "xml") {
                continue;
            }
            let mut head = vec![0u8; 4096];
            let Ok(n) = std::fs::File::open(&p).and_then(|mut f| f.read(&mut head)) else { continue };
            let text = String::from_utf8_lossy(&head[..n]);
            if let (Some(c), Some(stem)) = (OBJ_UUID.captures_iter(&text).find(|c| &c[1] == *kind), p.file_stem()) {
                out.insert(c[2].to_ascii_lowercase(), format!("{kind}.{}", stem.to_string_lossy()));
            }
        }
    }
    out
}

/// The object of a file under the root of an XML dump or an EDT project: `Catalogs/Товары/Forms/Ф/Ext/Form/Module.bsl`,
/// `src/Catalogs/Товары/ObjectModule.bsl` and `Catalogs/Товары.xml` → `Catalog.Товары`. None for the
/// configuration's own modules and anything outside the folders of objects.
pub fn object_of(rel: &Path) -> Option<String> {
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(s) => Some(s.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();
    let parts = if parts.first().is_some_and(|p| p == "src") { &parts[1..] } else { &parts[..] };
    let kind = FOLDERS.iter().find(|(f, _)| parts.first().is_some_and(|p| p == f))?.1;
    let name = parts.get(1)?;
    let name = name.strip_suffix(".xml").or_else(|| name.strip_suffix(".mdo")).unwrap_or(name);
    (!name.is_empty()).then(|| format!("{kind}.{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_to_object() {
        let o = |p: &str| object_of(Path::new(p));
        assert_eq!(o("Catalogs/Товары/Ext/ObjectModule.bsl").as_deref(), Some("Catalog.Товары"));
        assert_eq!(o("Catalogs/Товары/Forms/Форма/Ext/Form/Module.bsl").as_deref(), Some("Catalog.Товары"));
        assert_eq!(o("Catalogs/Товары.xml").as_deref(), Some("Catalog.Товары"));
        assert_eq!(o("src/Documents/Заказ/ObjectModule.bsl").as_deref(), Some("Document.Заказ"));
        assert_eq!(o("CommonModules/Общий/Ext/Module.bsl").as_deref(), Some("CommonModule.Общий"));
        assert_eq!(o("AccumulationRegisters/Продажи/Ext/RecordSetModule.bsl").as_deref(), Some("AccumulationRegister.Продажи"));
        assert_eq!(o("InformationRegisters/Цены/Ext/RecordSetModule.bsl").as_deref(), Some("InformationRegister.Цены"));
        assert_eq!(o("Reports/Анализ/Ext/ManagerModule.bsl").as_deref(), Some("Report.Анализ"));
        assert_eq!(o("DataProcessors/Стол/Ext/ObjectModule.bsl").as_deref(), Some("DataProcessor.Стол"));
        assert_eq!(o("ChartsOfAccounts/Хозрасчетный/Ext/ManagerModule.bsl").as_deref(), Some("ChartOfAccounts.Хозрасчетный"));
        assert_eq!(o("CommonCommands/Открыть/Ext/CommandModule.bsl").as_deref(), Some("CommonCommand.Открыть"));
        assert_eq!(o("Ext/SessionModule.bsl"), None);
        assert_eq!(o("src/Configuration/SessionModule.bsl"), None);
        assert_eq!(o("Module.bsl"), None);
    }

    #[test]
    fn uuid_text() {
        assert!(is_uuid("e378b913-fde9-4fdb-bf89-191adfde8259"));
        assert!(!is_uuid("Catalog.Товары"));
    }
}
