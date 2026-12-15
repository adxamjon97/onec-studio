//! Port of tools/edt-xml/layout.mjs: path correspondence XML dump <-> EDT src/.
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    Skip,
    Unknown,
    Text(String),
    Binary(String),
    Object(String),
    Convert(String, &'static str),
    Merge(String),
}

pub fn template_ext(t: &str) -> &'static str {
    match t {
        "SpreadsheetDocument" => "mxlx",
        "DataCompositionSchema" => "dcs",
        "DataCompositionAppearanceTemplate" => "dcsat",
        "TextDocument" => "txt",
        "BinaryData" => "bin",
        "AddIn" => "addin",
        "HTMLDocument" => "htmldoc",
        "GraphicalSchema" => "scheme",
        "ActiveDocument" => "bin",
        "GeographicalSchema" => "geos",
        _ => "bin",
    }
}
fn single_file_template(t: &str) -> bool {
    matches!(
        t,
        "SpreadsheetDocument"
            | "DataCompositionSchema"
            | "DataCompositionAppearanceTemplate"
            | "TextDocument"
            | "BinaryData"
    )
}

static MODULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Object|Manager|RecordSet|ValueManager|Command|)Module\.bsl$").unwrap()
});
static MODULE_BIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Object|Manager|RecordSet|ValueManager|Command|)Module\.bin$").unwrap()
});
static CONFIG_MODULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:ManagedApplication|OrdinaryApplication|Session|ExternalConnection)Module\.bsl$",
    )
    .unwrap()
});
static HELP_HTML: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Help/[^/]+\.html$").unwrap());
static PICTURE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Picture/[^/]+$").unwrap());
static TEMPLATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Template\.(xml|txt|bin)$").unwrap());
static TEMPLATE_HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Template/[^/]+\.html$").unwrap());
static XSD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^/]+\.xsd$").unwrap());
static LANG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^Languages/[^/]+\.xml$").unwrap());
static CFG_PIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(MainSectionPicture|Splash|Logo)/Picture\.(\w+)$").unwrap());
static PARENT_CF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ParentConfigurations/[^/]+\.cf$").unwrap());

const OWNED: [&str; 4] = ["Forms", "Templates", "Commands", "Recalculations"];

fn owner_mdo(parts: &[&str]) -> String {
    format!("{}/{}.mdo", parts.join("/"), parts[parts.len() - 1])
}
fn object_of<'a>(parts: &'a [&'a str]) -> &'a [&'a str] {
    match parts
        .iter()
        .enumerate()
        .position(|(k, p)| k > 0 && OWNED.contains(p))
    {
        Some(i) => &parts[..i],
        None => parts,
    }
}

pub fn plan_from_xml(rel: &str, template_type: &dyn Fn(&str) -> Option<String>) -> Plan {
    use Plan::*;
    if rel == "ConfigDumpInfo.xml" || (!rel.contains('/') && !rel.ends_with(".xml")) {
        return Skip;
    }
    if rel == "Configuration.xml" {
        return Object("Configuration/Configuration.mdo".into());
    }
    if rel.starts_with("Interfaces/") {
        return Skip;
    }
    if let Some(r) = rel.strip_prefix("Ext/") {
        return plan_configuration_ext(r);
    }
    if LANG.is_match(rel) {
        return Skip;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if rel.ends_with(".xml") && !rel.contains("/Ext/") {
        let last = parts[parts.len() - 1];
        let name = &last[..last.len() - 4];
        if parts.len() >= 2 && OWNED.contains(&parts[parts.len() - 2]) {
            return Merge(owner_mdo(&parts[..parts.len() - 2]));
        }
        let mut v: Vec<&str> = parts[..parts.len() - 1].to_vec();
        let mdo = format!("{name}.mdo");
        v.push(name);
        v.push(&mdo);
        return Object(v.join("/"));
    }
    let Some(i) = rel.find("/Ext/") else {
        return Unknown;
    };
    let (owner, rest) = (&rel[..i], &rel[i + 5..]);
    let owner_parts: Vec<&str> = owner.split('/').collect();
    let object_root = object_of(&owner_parts);
    let t = |s: String| Text(s);
    if MODULE.is_match(rest) {
        return t(format!("{owner}/{rest}"));
    }
    if MODULE_BIN.is_match(rest) {
        return Binary(format!("{owner}/{}.bsl", &rest[..rest.len() - 4]));
    }
    if rest == "Package.bin" {
        return t(format!("{owner}/Package.xdto"));
    }
    if rest == "WSDefinition.xml" {
        return t(format!("{owner}/WsDefinitions.wsdl"));
    }
    if XSD.is_match(rest) {
        return t(format!("{owner}/{rest}"));
    }
    if rest == "Style.xml" {
        return Convert(format!("{owner}/Style.style"), "style");
    }
    if rest == "AdditionalIndexes.xml" {
        return Convert(format!("{owner}/AdditionalIndexes.aindex"), "aindex");
    }
    if rest == "Form/Module.bsl" {
        return t(format!("{owner}/Module.bsl"));
    }
    if let Some(r) = rest.strip_prefix("Form/Items/") {
        return Binary(format!("{owner}/Items/{r}"));
    }
    if rest == "Form.xml" {
        return Convert(format!("{owner}/Form.form"), "form");
    }
    if rest == "Form.bin" {
        return Convert(format!("{owner}/Form.oform"), "ordinary-form");
    }
    if [
        "Help.xml",
        "Picture.xml",
        "Predefined.xml",
        "Content.xml",
        "Aggregates.xml",
    ]
    .contains(&rest)
    {
        return Merge(owner_mdo(object_root));
    }
    if HELP_HTML.is_match(rest) {
        return t(format!("{owner}/{rest}"));
    }
    if rest.starts_with("Help/") {
        return Binary(format!("{owner}/{rest}"));
    }
    if PICTURE.is_match(rest) {
        return Binary(format!("{owner}/{}", &rest[8..]));
    }
    match rest {
        "Rights.xml" => return Convert(format!("{owner}/Rights.rights"), "rights"),
        "CommandInterface.xml" => return Convert(format!("{owner}/CommandInterface.cmi"), "cmi"),
        "Schedule.xml" => return Convert(format!("{owner}/Schedule.schedule"), "schedule"),
        "Flowchart.xml" => return Convert(format!("{owner}/Flowchart.scheme"), "flowchart"),
        _ => {}
    }
    let ttype =
        || template_type(&format!("{owner}.xml")).unwrap_or_else(|| "SpreadsheetDocument".into());
    if let Some(c) = TEMPLATE.captures(rest) {
        let ext = template_ext(&ttype());
        let target = format!("{owner}/Template.{ext}");
        return match (&c[1], ext) {
            ("txt", _) => Text(target),
            ("bin", _) => Binary(target),
            (_, "dcs") => Convert(target, "template-dcs"),
            (_, "dcsat") => Text(target),
            (_, "mxlx") => Convert(target, "template-mxlx"),
            (_, "htmldoc") => Convert(target, "template-htmldoc"),
            (_, "scheme") => Convert(target, "template-scheme"),
            (_, "addin") => Convert(target, "template-addin"),
            (_, "geos") => Convert(target, "template-geos"),
            (_, "txt") => Convert(target, "template-txt"),
            _ => Convert(target, "template-bin"),
        };
    }
    if TEMPLATE_HTML.is_match(rest) {
        return t(format!("{owner}/{}", &rest[9..]));
    }
    if rest.starts_with("Template/") && !single_file_template(&ttype()) {
        return Binary(format!("{owner}/{}", &rest[9..]));
    }
    Unknown
}

fn plan_configuration_ext(rest: &str) -> Plan {
    use Plan::*;
    if HELP_HTML.is_match(rest) {
        return Text(format!("Configuration/{rest}"));
    }
    if rest.starts_with("Help/") {
        return Binary(format!("Configuration/{rest}"));
    }
    if CONFIG_MODULE.is_match(rest) {
        return Text(format!("Configuration/{rest}"));
    }
    if rest == "MobileClientSignature.bin" {
        return Binary("Configuration/MobileClientSign.bin".into());
    }
    if let Some(c) = CFG_PIC.captures(rest) {
        return Binary(format!("Configuration/{}.{}", &c[1], &c[2]));
    }
    let conv: Option<(&str, &'static str)> = match rest {
        "CommandInterface.xml" => Some(("Configuration/CommandInterface.cmi", "cmi")),
        "MainSectionCommandInterface.xml" => {
            Some(("Configuration/MainSectionCommandInterface.cmi", "cmi"))
        }
        "ClientApplicationInterface.xml" => {
            Some(("Configuration/ClientApplicationInterface.cai", "cai"))
        }
        "HomePageWorkArea.xml" => Some(("Configuration/HomePageWorkArea.hpwa", "hpwa")),
        "ParentConfigurations.bin" => {
            Some(("Configuration/Configuration.distr", "parent-configurations"))
        }
        "StandaloneConfigurationContent.bin" => {
            Some(("Configuration/MobileApplicationContent.scc", "scc"))
        }
        _ => None,
    };
    if let Some((t, c)) = conv {
        return Convert(t.into(), c);
    }
    if PARENT_CF.is_match(rest) {
        return Binary(format!("Configuration/{rest}"));
    }
    Merge("Configuration/Configuration.mdo".into())
}

pub fn external_folder(class: &str) -> Option<&'static str> {
    match class {
        "ExternalDataProcessor" => Some("ExternalDataProcessors"),
        "ExternalReport" => Some("ExternalReports"),
        _ => None,
    }
}

static ROOT_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<MetaDataObject\b[^>]*>\s*<(\w+)").unwrap());

/// name -> EDT folder for external objects; empty for a configuration/extension.
pub fn external_objects(
    files: &[String],
    head: &dyn Fn(&str) -> String,
) -> HashMap<String, &'static str> {
    let mut out = HashMap::new();
    if files.iter().any(|f| f == "Configuration.xml") {
        return out;
    }
    for rel in files {
        if rel.contains('/') || !rel.ends_with(".xml") || rel == "ConfigDumpInfo.xml" {
            continue;
        }
        if let Some(c) = ROOT_CLASS.captures(&head(rel)) {
            if let Some(f) = external_folder(&c[1]) {
                out.insert(rel[..rel.len() - 4].to_string(), f);
            }
        }
    }
    out
}

pub fn external_rel(rel: &str, ext: &HashMap<String, &'static str>) -> String {
    if ext.is_empty() {
        return rel.into();
    }
    let key = match rel.find('/') {
        Some(i) => &rel[..i],
        None => rel.strip_suffix(".xml").unwrap_or(rel),
    };
    match ext.get(key) {
        Some(f) => format!("{f}/{rel}"),
        None => rel.into(),
    }
}

pub fn dump_rel(rel: &str) -> String {
    for p in ["ExternalDataProcessors/", "ExternalReports/"] {
        if let Some(r) = rel.strip_prefix(p) {
            return r.into();
        }
    }
    rel.into()
}
