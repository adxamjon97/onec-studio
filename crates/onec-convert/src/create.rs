//! New metadata objects and objects borrowed into an extension, in an XML dump or a 1C:EDT project (ED-6).
//!
//! The object is made as EDT writes it (`templates/new/<Kind>.mdo`: what EDT keeps of a new object, from
//! cc-1c-skills meta-compile (MIT) through our xml2edt), so in an EDT project it is written as it is. In an XML
//! dump it is translated by our edt2xml (in a small project of the dump's Configuration.xml and languages): the
//! learned schema writes every property of the dump's format, as the Configurator does.
//!
//! A borrowed object carries what 1C needs to accept the extension (as the Configurator writes it, checked on
//! real dumps): the uuid of the object of the configuration, the modes of a common module, the code of a
//! catalog, the periodicity and write mode of an information register.
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// A kind of object that can be created or borrowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// `Catalog`
    pub class: &'static str,
    /// `Catalogs`: the folder of the dump and of `src`.
    pub folder: &'static str,
    /// `catalogs`: the list of Configuration.mdo.
    pub edt_list: &'static str,
    /// `Справочник`
    pub title: &'static str,
    /// The module made with the object (it opens in the editor).
    pub module: &'static str,
    template: &'static str,
}

macro_rules! kind {
    ($class:literal, $folder:literal, $list:literal, $title:literal, $module:literal) => {
        Kind {
            class: $class,
            folder: $folder,
            edt_list: $list,
            title: $title,
            module: $module,
            template: include_str!(concat!("../templates/new/", $class, ".mdo")),
        }
    };
}

/// In the order of the Configurator's tree.
pub const KINDS: &[Kind] = &[
    kind!("CommonModule", "CommonModules", "commonModules", "Общий модуль", "Module.bsl"),
    kind!("Constant", "Constants", "constants", "Константа", "ValueManagerModule.bsl"),
    kind!("Catalog", "Catalogs", "catalogs", "Справочник", "ObjectModule.bsl"),
    kind!("Document", "Documents", "documents", "Документ", "ObjectModule.bsl"),
    kind!("Enum", "Enums", "enums", "Перечисление", "ManagerModule.bsl"),
    kind!("Report", "Reports", "reports", "Отчёт", "ObjectModule.bsl"),
    kind!("DataProcessor", "DataProcessors", "dataProcessors", "Обработка", "ObjectModule.bsl"),
    kind!("InformationRegister", "InformationRegisters", "informationRegisters", "Регистр сведений", "RecordSetModule.bsl"),
    kind!("AccumulationRegister", "AccumulationRegisters", "accumulationRegisters", "Регистр накопления", "RecordSetModule.bsl"),
];

pub fn kind(class: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.class == class)
}

/// An object of a configuration or extension.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Obj {
    pub class: String,
    pub name: String,
    pub adopted: bool,
}

/// What a creation wrote: the files (the module last) and what the converter said in passing.
#[derive(Clone, Debug, Default)]
pub struct Made {
    pub files: Vec<PathBuf>,
    pub module: PathBuf,
}

enum Layout {
    /// `Configuration.xml` in the root
    Xml,
    /// `DT-INF/PROJECT.PMF`, sources in `src`
    Edt,
}

fn layout(root: &Path) -> Result<Layout> {
    if root.join("DT-INF/PROJECT.PMF").exists() && root.join("src/Configuration/Configuration.mdo").exists() {
        Ok(Layout::Edt)
    } else if root.join("Configuration.xml").exists() {
        Ok(Layout::Xml)
    } else {
        bail!("{}: не конфигурация и не расширение (нет Configuration.xml или src/Configuration)", root.display())
    }
}

fn read(p: &Path) -> Result<String> {
    let b = std::fs::read(p).with_context(|| format!("не прочитан {}", p.display()))?;
    Ok(String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string())
}

/// A name of 1C: a letter or `_` first, then letters, digits and `_`.
pub fn valid_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_') && c.all(|x| x.is_alphanumeric() || x == '_')
}

/// A synonym from a name: `ВидыЦенПоставщиков` → «Виды цен поставщиков», a prefix `П_` left out.
pub fn synonym_of(name: &str) -> String {
    let body = match name.find('_') {
        Some(i) if i > 0 && i < name.len() - 1 => &name[i + 1..],
        _ => name,
    };
    let cs: Vec<char> = body.chars().collect();
    let mut out = String::new();
    for (i, &ch) in cs.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| cs[j]);
        let next = cs.get(i + 1).copied();
        if ch == '_' {
            out.push(' ');
        } else if ch.is_uppercase() && prev.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
            out.push(' ');
            // an abbreviation (WB, НДС) stays as it is
            if next.is_some_and(|n| n.is_uppercase()) {
                out.push(ch);
            } else {
                out.extend(ch.to_lowercase());
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// The prefix of an extension's own objects (`NamePrefix`), when the project is an extension.
pub fn name_prefix(root: &Path) -> Option<String> {
    let t = match layout(root).ok()? {
        Layout::Xml => read(&root.join("Configuration.xml")).ok()?,
        Layout::Edt => read(&root.join("src/Configuration/Configuration.mdo")).ok()?,
    };
    let tag = if t.contains("<NamePrefix>") { "NamePrefix" } else { "namePrefix" };
    between(&t, &format!("<{tag}>"), &format!("</{tag}>")).filter(|p| !p.is_empty()).map(str::to_string)
}

/// The project is an extension.
pub fn is_extension(root: &Path) -> bool {
    match layout(root) {
        Ok(Layout::Xml) => read(&root.join("Configuration.xml")).is_ok_and(|t| t.contains("<ConfigurationExtensionPurpose>")),
        Ok(Layout::Edt) => read(&root.join("src/Configuration/Configuration.mdo")).is_ok_and(|t| t.contains("<configurationExtensionPurpose>")),
        Err(_) => false,
    }
}

fn between<'a>(t: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let s = t.find(open)? + open.len();
    let e = t[s..].find(close)? + s;
    Some(t[s..e].trim())
}

/// The objects of the kinds above in a configuration or extension, borrowed ones marked.
pub fn objects(root: &Path) -> Result<Vec<Obj>> {
    let mut out = Vec::new();
    match layout(root)? {
        Layout::Xml => {
            let t = read(&root.join("Configuration.xml"))?;
            let child = between(&t, "<ChildObjects>", "</ChildObjects>").unwrap_or("");
            let re = regex::Regex::new(r"<(\w+)>([^<]+)</\w+>").unwrap();
            for c in re.captures_iter(child) {
                let Some(k) = kind(&c[1]) else { continue };
                let name = c[2].trim().to_string();
                let file = root.join(k.folder).join(format!("{name}.xml"));
                let adopted = read(&file).is_ok_and(|x| x.contains("<ObjectBelonging>Adopted</ObjectBelonging>"));
                out.push(Obj { class: k.class.into(), name, adopted });
            }
        }
        Layout::Edt => {
            let t = read(&root.join("src/Configuration/Configuration.mdo"))?;
            let re = regex::Regex::new(r"<(\w+)>(\w+)\.([^<]+)</\w+>").unwrap();
            for c in re.captures_iter(&t) {
                let Some(k) = kind(&c[2]).filter(|k| k.edt_list == &c[1]) else { continue };
                let name = c[3].trim().to_string();
                let file = root.join("src").join(k.folder).join(&name).join(format!("{name}.mdo"));
                let adopted = read(&file).is_ok_and(|x| x.contains("<objectBelonging>Adopted</objectBelonging>"));
                out.push(Obj { class: k.class.into(), name, adopted });
            }
        }
    }
    Ok(out)
}

fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn xml_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The template of the kind with a name, synonym and new uuids.
fn own_mdo(k: &Kind, name: &str, synonym: &str) -> String {
    let t = k.template.replace("{name}", name).replace("{syn}", &xml_text(synonym));
    let mut out = String::with_capacity(t.len());
    let mut rest = t.as_str();
    while let Some(i) = rest.find("{u}") {
        out.push_str(&rest[..i]);
        out.push_str(&uuid());
        rest = &rest[i + 3..];
    }
    out.push_str(rest);
    out
}

/// The properties a borrowed object takes over: (EDT name, what EDT does not write) in the order of the
/// object; the order of `<extension>` comes after.
fn adopted_props(class: &str) -> (&'static [(&'static str, &'static str)], &'static [&'static str]) {
    match class {
        "CommonModule" => (
            &[
                ("global", "false"),
                ("clientManagedApplication", "false"),
                ("server", "false"),
                ("externalConnection", "false"),
                ("clientOrdinaryApplication", "false"),
                ("serverCall", "false"),
                ("returnValuesReuse", "DontUse"),
            ],
            &["global", "clientManagedApplication", "server", "externalConnection", "serverCall", "clientOrdinaryApplication", "returnValuesReuse"],
        ),
        "Catalog" => (&[("codeLength", ""), ("codeType", ""), ("codeAllowedLength", "")], &["codeLength", "codeAllowedLength", "codeType"]),
        "InformationRegister" => (
            &[("informationRegisterPeriodicity", "Nonperiodical"), ("writeMode", "Independent")],
            &["informationRegisterPeriodicity", "writeMode"],
        ),
        _ => (&[], &[]),
    }
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The uuid and the properties to take over of an object of the configuration `base`.
fn base_object(base: &Path, k: &Kind, name: &str) -> Result<(String, Vec<(&'static str, String)>)> {
    let (props, _) = adopted_props(k.class);
    let uuid_re = regex::Regex::new(r#"uuid="([0-9a-fA-F-]{36})""#).unwrap();
    let mut vals = Vec::new();
    let id;
    match layout(base)? {
        Layout::Xml => {
            let t = read(&base.join(k.folder).join(format!("{name}.xml")))?;
            let head = t.find(&format!("<{} ", k.class)).map(|i| &t[i..]).unwrap_or(&t);
            id = uuid_re.captures(head).map(|c| c[1].to_string()).context("нет uuid объекта")?;
            let p = between(&t, "<Properties>", "</Properties>").unwrap_or("");
            for (n, _) in props {
                let tag = upper_first(n);
                if let Some(v) = between(p, &format!("<{tag}>"), &format!("</{tag}>")) {
                    vals.push((*n, v.to_string()));
                }
            }
        }
        Layout::Edt => {
            let t = read(&base.join("src").join(k.folder).join(name).join(format!("{name}.mdo")))?;
            id = uuid_re.captures(&t).map(|c| c[1].to_string()).context("нет uuid объекта")?;
            for (n, _) in props {
                if let Some(v) = between(&t, &format!("\n  <{n}>"), &format!("</{n}>")) {
                    vals.push((*n, v.to_string()));
                }
            }
        }
    }
    Ok((id, vals))
}

/// A borrowed object as EDT writes it.
fn adopted_mdo(k: &Kind, name: &str, base_id: &str, vals: &[(&'static str, String)], v854: bool) -> String {
    let (props, ext_order) = adopted_props(k.class);
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s += &format!(
        "<mdclass:{c} xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:mdclass=\"http://g5.1c.ru/v8/dt/metadata/mdclass\" \
         xmlns:mdclassExtension=\"http://g5.1c.ru/v8/dt/metadata/mdclass/extension\" uuid=\"{u}\" extendedConfigurationObject=\"{base_id}\">\n",
        c = k.class,
        u = uuid()
    );
    // the produced types of the kind, new ids
    if let Some(pt) = between(k.template, "<producedTypes>", "</producedTypes>") {
        s += "  <producedTypes>\n";
        for line in pt.lines().map(str::trim).filter(|l| !l.is_empty()) {
            s += &format!("    {}\n", line.replacen("{u}", &uuid(), 1).replacen("{u}", &uuid(), 1));
        }
        s += "  </producedTypes>\n";
    }
    s += &format!("  <name>{name}</name>\n  <objectBelonging>Adopted</objectBelonging>\n");
    s += &format!("  <extension xsi:type=\"mdclassExtension:{}Extension\">\n", k.class);
    s += "    <extendedConfigurationObject>Checked</extendedConfigurationObject>\n";
    for p in ext_order {
        s += &format!("    <{p}>Checked</{p}>\n");
    }
    if v854 {
        s += "    <actionOnConfigurationObjectMissing>Checked</actionOnConfigurationObjectMissing>\n";
    }
    s += "  </extension>\n";
    if v854 {
        s += "  <actionOnConfigurationObjectMissing>Auto</actionOnConfigurationObjectMissing>\n";
    }
    for (p, default) in props {
        if let Some((_, v)) = vals.iter().find(|(n, _)| n == p) {
            if v != default {
                s += &format!("  <{p}>{v}</{p}>\n");
            }
        }
    }
    s += &format!("</mdclass:{}>\n", k.class);
    s
}

/// The format of the project: `2.20`… of the dump, or of the EDT project's platform.
fn format_of(root: &Path) -> Result<String> {
    Ok(match layout(root)? {
        Layout::Xml => {
            let t = read(&root.join("Configuration.xml"))?;
            regex::Regex::new(r#"<MetaDataObject [^>]*version="([0-9.]+)""#)
                .unwrap()
                .captures(&t)
                .map(|c| c[1].to_string())
                .unwrap_or_else(|| "2.20".into())
        }
        Layout::Edt => {
            let t = read(&root.join("DT-INF/PROJECT.PMF")).unwrap_or_default();
            let rt = between(&t, "Runtime-Version:", "\n").unwrap_or("8.3.27").to_string();
            let n: Vec<u32> = rt.split('.').map(|x| x.trim().parse().unwrap_or(0)).collect();
            let v = (n.first().copied().unwrap_or(8), n.get(1).copied().unwrap_or(3), n.get(2).copied().unwrap_or(27));
            if v >= (8, 5, 4) {
                "2.22".into()
            } else if v >= (8, 5, 0) {
                "2.21".into()
            } else {
                "2.20".into()
            }
        }
    })
}

/// Creates an own object of `class` in the configuration or extension `root`.
pub fn create(root: &Path, class: &str, name: &str, synonym: &str) -> Result<Made> {
    let k = kind(class).with_context(|| format!("вид {class} пока не создаётся"))?;
    check_new(root, k, name)?;
    let syn = if synonym.trim().is_empty() { synonym_of(name) } else { synonym.trim().to_string() };
    let mdo = own_mdo(k, name, &syn);
    write_object(root, k, name, &mdo)
}

/// Borrows the object `class.name` of the configuration `base` into the extension `ext`.
pub fn adopt(ext: &Path, base: &Path, class: &str, name: &str) -> Result<Made> {
    let k = kind(class).with_context(|| format!("вид {class} пока не заимствуется"))?;
    if !is_extension(ext) {
        bail!("{}: не расширение", ext.display());
    }
    if !objects(base)?.iter().any(|o| o.class == class && o.name == name) {
        bail!("в конфигурации нет объекта {class}.{name}");
    }
    check_new(ext, k, name)?;
    let (id, vals) = base_object(base, k, name)?;
    let mdo = adopted_mdo(k, name, &id, &vals, format_of(ext)? == "2.22");
    write_object(ext, k, name, &mdo)
}

fn check_new(root: &Path, k: &Kind, name: &str) -> Result<()> {
    if !valid_name(name) {
        bail!("имя «{name}»: только буквы, цифры и _, первой — буква или _");
    }
    if objects(root)?.iter().any(|o| o.class == k.class && o.name.to_lowercase() == name.to_lowercase()) {
        bail!("{} «{name}» уже есть", k.title);
    }
    Ok(())
}

fn write_object(root: &Path, k: &Kind, name: &str, mdo: &str) -> Result<Made> {
    match layout(root)? {
        Layout::Edt => {
            let dir = root.join("src").join(k.folder).join(name);
            std::fs::create_dir_all(&dir)?;
            let file = dir.join(format!("{name}.mdo"));
            std::fs::write(&file, mdo)?;
            let module = dir.join(k.module);
            if !module.exists() {
                std::fs::write(&module, "")?;
            }
            let cfg = root.join("src/Configuration/Configuration.mdo");
            let t = read(&cfg)?;
            std::fs::write(&cfg, register_edt(&t, k, name))?;
            Ok(Made { files: vec![file, cfg], module })
        }
        Layout::Xml => {
            let xml = via_edt(root, k, name, mdo)?;
            let file = root.join(k.folder).join(format!("{name}.xml"));
            std::fs::create_dir_all(file.parent().unwrap())?;
            std::fs::write(&file, xml)?;
            let module = root.join(k.folder).join(name).join("Ext").join(k.module);
            std::fs::create_dir_all(module.parent().unwrap())?;
            if !module.exists() {
                std::fs::write(&module, "\u{feff}")?;
            }
            let cfg = root.join("Configuration.xml");
            let raw = std::fs::read(&cfg)?;
            let t = String::from_utf8_lossy(&raw).into_owned();
            std::fs::write(&cfg, register_xml(&t, k, name)?)?;
            Ok(Made { files: vec![file, cfg], module })
        }
    }
}

/// The list of the kind in Configuration.mdo: after its last one, or before the first list that comes later.
fn register_edt(t: &str, k: &Kind, name: &str) -> String {
    let line = format!("  <{l}>{c}.{name}</{l}>\n", l = k.edt_list, c = k.class);
    let order: Vec<&str> = crate::to_edt::configuration::CHILD_FEATURES.iter().map(|(_, l)| *l).collect();
    let me = order.iter().position(|l| *l == k.edt_list).unwrap_or(order.len());
    // the last line of this list or of an earlier one, after the languages
    let mut at = None;
    let mut pos = 0;
    for l in t.split_inclusive('\n') {
        let s = l.trim_start();
        if l.starts_with("  <") && !l.starts_with("   ") {
            if let Some(tag) = s.strip_prefix('<').and_then(|x| x.split(['>', ' ']).next()) {
                if let Some(i) = order.iter().position(|o| *o == tag) {
                    if i <= me {
                        at = Some(pos + l.len());
                    } else if at.is_none() {
                        at = Some(pos);
                    }
                }
            }
        }
        if l.starts_with("  </languages>") && at.is_none() {
            at = Some(pos + l.len());
        }
        pos += l.len();
    }
    let at = at.unwrap_or_else(|| t.rfind("</mdclass:Configuration>").unwrap_or(t.len()));
    format!("{}{line}{}", &t[..at], &t[at..])
}

/// `<Catalog>Name</Catalog>` in ChildObjects of Configuration.xml, in the order of the Configurator.
fn register_xml(t: &str, k: &Kind, name: &str) -> Result<String> {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let item = format!("\t\t\t<{c}>{name}</{c}>{nl}", c = k.class);
    if let Some(i) = t.find("<ChildObjects/>") {
        return Ok(format!("{}<ChildObjects>{nl}{item}\t\t</ChildObjects>{}", &t[..i], &t[i + "<ChildObjects/>".len()..]));
    }
    let open = t.find("<ChildObjects>").context("в Configuration.xml нет ChildObjects")? + "<ChildObjects>".len();
    let close = t[open..].find("</ChildObjects>").context("в Configuration.xml нет </ChildObjects>")? + open;
    let order = crate::from_edt::config::CHILD_ORDER;
    let me = order.iter().position(|c| *c == k.class).unwrap_or(order.len());
    let re = regex::Regex::new(r"(?m)^[ \t]*<(\w+)>[^<]*</\w+>\r?\n").unwrap();
    let mut at = None;
    for m in re.captures_iter(&t[open..close]) {
        let whole = m.get(0).unwrap();
        let i = order.iter().position(|c| *c == &m[1]).unwrap_or(order.len());
        if i <= me {
            at = Some(open + whole.end());
        } else if at.is_none() {
            at = Some(open + whole.start());
        }
    }
    let at = match at {
        Some(a) => a,
        None => t[..close].rfind('\n').map_or(close, |i| i + 1),
    };
    Ok(format!("{}{item}{}", &t[..at], &t[at..]))
}

/// The XML of the object for the dump `root`: a project of its Configuration.xml (only the languages in it)
/// to EDT, the object added, back to XML.
fn via_edt(root: &Path, k: &Kind, name: &str, mdo: &str) -> Result<Vec<u8>> {
    let tmp = std::env::temp_dir().join(format!("onec-create-{}-{}", std::process::id(), uuid()));
    let res = (|| -> Result<Vec<u8>> {
        let xml = tmp.join("xml");
        std::fs::create_dir_all(xml.join("Languages"))?;
        let raw = std::fs::read(root.join("Configuration.xml"))?;
        let t = String::from_utf8_lossy(&raw).into_owned();
        let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
        let mut langs = String::new();
        for o in regex::Regex::new(r"<Language>([^<]+)</Language>").unwrap().captures_iter(&t) {
            langs += &format!("\t\t\t<Language>{}</Language>{nl}", &o[1]);
            let f = format!("{}.xml", &o[1]);
            std::fs::copy(root.join("Languages").join(&f), xml.join("Languages").join(&f))?;
        }
        let open = t.find("<ChildObjects>").context("в Configuration.xml нет ChildObjects")?;
        let close = t.find("</ChildObjects>").context("в Configuration.xml нет </ChildObjects>")?;
        let trimmed = format!("{}<ChildObjects>{nl}{langs}\t\t{}", &t[..open], &t[close..]);
        std::fs::write(xml.join("Configuration.xml"), trimmed)?;
        let edt = tmp.join("edt");
        crate::quietly(|| crate::api::convert_code("xml2edt", &xml, &edt, &["--no-keep"]))?;
        let dir = edt.join("src").join(k.folder).join(name);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join(format!("{name}.mdo")), mdo)?;
        let cfg = edt.join("src/Configuration/Configuration.mdo");
        std::fs::write(&cfg, register_edt(&read(&cfg)?, k, name))?;
        let out = tmp.join("out");
        crate::quietly(|| crate::api::convert_code("edt2xml", &edt, &out, &[]))?;
        let b = std::fs::read(out.join(k.folder).join(format!("{name}.xml"))).context("объект не переведён в XML")?;
        // the dump's own version: 2.18 and 2.20 objects of these kinds are the same, edt2xml writes 2.20 at least
        let want = format_of(root)?;
        let s = String::from_utf8_lossy(&b);
        let s = regex::Regex::new(r#"(<MetaDataObject [^>]*version=")[0-9.]+""#).unwrap().replace(&s, format!("${{1}}{want}\"").as_str());
        Ok(s.into_owned().into_bytes())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synonyms_and_names() {
        assert_eq!(synonym_of("ВидыЦенПоставщиков"), "Виды цен поставщиков");
        assert_eq!(synonym_of("П_СкладыWB"), "Склады WB");
        assert_eq!(synonym_of("Документ1"), "Документ1");
        assert!(valid_name("П_Склады1") && !valid_name("1Склад") && !valid_name("Склад-1") && !valid_name(""));
    }

    #[test]
    fn edt_list_goes_in_order() {
        let t = "<x>\n  <languages uuid=\"1\">\n    <name>Р</name>\n  </languages>\n  <catalogs>Catalog.А</catalogs>\n  <reports>Report.Б</reports>\n</mdclass:Configuration>\n";
        let k = kind("Document").unwrap();
        let r = register_edt(t, k, "Д");
        assert!(r.contains("<catalogs>Catalog.А</catalogs>\n  <documents>Document.Д</documents>\n  <reports>"), "{r}");
        let k = kind("CommonModule").unwrap();
        let r = register_edt(t, k, "М");
        assert!(r.contains("</languages>\n  <commonModules>CommonModule.М</commonModules>\n  <catalogs>"), "{r}");
    }

    #[test]
    fn xml_child_goes_in_order() {
        let t = "<a>\r\n\t\t<ChildObjects>\r\n\t\t\t<Language>Р</Language>\r\n\t\t\t<Catalog>А</Catalog>\r\n\t\t\t<Report>Б</Report>\r\n\t\t</ChildObjects>\r\n";
        let r = register_xml(t, kind("Enum").unwrap(), "П").unwrap();
        assert!(r.contains("<Catalog>А</Catalog>\r\n\t\t\t<Enum>П</Enum>\r\n\t\t\t<Report>"), "{r}");
        let r = register_xml("<a>\n\t\t<ChildObjects/>\n", kind("Enum").unwrap(), "П").unwrap();
        assert!(r.contains("<ChildObjects>\n\t\t\t<Enum>П</Enum>\n\t\t</ChildObjects>"), "{r}");
    }
}
