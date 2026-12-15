//! Port of configuration.mjs (xml2edt): Configuration.xml -> Configuration.mdo.
use crate::common::fs::read_file;
use crate::common::shape::{lc, record_props};
use crate::common::warn::warn;
use crate::to_edt::object;
use crate::tree::parse::{self, Element};
use crate::tree::write::{a, ch, empty, serialize_edt, tx, N};
use crate::tree::xml::xml;
use anyhow::Result;
use std::path::Path;

pub(crate) const CHILD_FEATURES: &[(&str, &str)] = &[
    ("Subsystem", "subsystems"),
    ("StyleItem", "styleItems"),
    ("Style", "styles"),
    ("CommonPicture", "commonPictures"),
    ("Interface", "interfaces"),
    ("SessionParameter", "sessionParameters"),
    ("Role", "roles"),
    ("CommonTemplate", "commonTemplates"),
    ("FilterCriterion", "filterCriteria"),
    ("CommonModule", "commonModules"),
    ("CommonAttribute", "commonAttributes"),
    ("ExchangePlan", "exchangePlans"),
    ("XDTOPackage", "xDTOPackages"),
    ("WebService", "webServices"),
    ("HTTPService", "httpServices"),
    ("WSReference", "wsReferences"),
    ("EventSubscription", "eventSubscriptions"),
    ("ScheduledJob", "scheduledJobs"),
    ("SettingsStorage", "settingsStorages"),
    ("FunctionalOption", "functionalOptions"),
    ("FunctionalOptionsParameter", "functionalOptionsParameters"),
    ("DefinedType", "definedTypes"),
    ("CommonCommand", "commonCommands"),
    ("CommandGroup", "commandGroups"),
    ("Constant", "constants"),
    ("CommonForm", "commonForms"),
    ("Catalog", "catalogs"),
    ("Document", "documents"),
    ("DocumentNumerator", "documentNumerators"),
    ("Sequence", "sequences"),
    ("DocumentJournal", "documentJournals"),
    ("Enum", "enums"),
    ("Report", "reports"),
    ("DataProcessor", "dataProcessors"),
    ("InformationRegister", "informationRegisters"),
    ("AccumulationRegister", "accumulationRegisters"),
    ("ChartOfCharacteristicTypes", "chartsOfCharacteristicTypes"),
    ("ChartOfAccounts", "chartsOfAccounts"),
    ("AccountingRegister", "accountingRegisters"),
    ("ChartOfCalculationTypes", "chartsOfCalculationTypes"),
    ("CalculationRegister", "calculationRegisters"),
    ("BusinessProcess", "businessProcesses"),
    ("Task", "tasks"),
    ("ExternalDataSource", "externalDataSources"),
    ("IntegrationService", "integrationServices"),
    ("Bot", "bots"),
];

fn default_of(n: &str) -> Option<&'static str> {
    Some(match n {
        "MainClientApplicationWindowMode" => "Normal",
        "SynchronousPlatformExtensionAndAddInCallUseMode" => "Use",
        "ModalityUseMode" => "Use",
        "DatabaseTablespacesUseMode" => "DontUse",
        "DataLockControlMode" => "Automatic",
        "InterfaceCompatibilityMode" => "Taxi",
        "MainClientApplicationWindowInterfaceVariant" => "NavigationLeft",
        "ClientApplicationTheme" => "Auto",
        "ClientApplicationWindowsOpenVariant" => "OpenDataInTabs",
        "ConfigurationExtensionCompatibilityMode" => "Version8_5_1",
        "Version85InterfaceMigrationMode" => "DontUse",
        "ConfigurationExtensionPurpose" => "Patch",
        _ => return None,
    })
}

struct Ctx {
    main_picture: bool,
    splash: bool,
    logo: bool,
    extension: bool,
}

fn localized(f: &str, x: &Element) -> Vec<N> {
    x.kids_named("item")
        .map(|i| {
            ch(
                f,
                vec![
                    tx("key", i.kid_text("lang").unwrap_or("")),
                    tx("value", i.kid_text("content").unwrap_or("")),
                ],
            )
        })
        .collect()
}
fn compat(v: &str) -> String {
    match v.strip_prefix("Version") {
        Some(r) if r.starts_with(|c: char| c.is_ascii_digit()) => r.replace('_', "."),
        _ => v.into(),
    }
}

fn mobile_functionalities(x: &Element) -> Vec<N> {
    const FIRST: &str = "Biometrics";
    let list: Vec<N> = x
        .children
        .iter()
        .filter(|i| i.kid_text("use") == Some("true"))
        .map(|i| {
            let n = i.kid_text("functionality").unwrap_or("undefined");
            let mut c = if n == FIRST {
                vec![]
            } else {
                vec![tx("functionality", n)]
            };
            c.push(tx("use", "true"));
            ch("functionality", c)
        })
        .collect();
    let msgs: Vec<N> = x
        .kids_named("permissionMessage")
        .map(|m| {
            let n = m.kid_text("permission");
            for c in &m.children {
                if c.local != "permission" && c.local != "description" {
                    warn("drop", "config-permission-message", &c.local);
                }
            }
            let mut c = match n {
                Some(n) if !n.is_empty() && n != FIRST => vec![tx("permission", n)],
                _ => vec![],
            };
            if let Some(d) = m.kid("description") {
                c.extend(localized("description", d));
            }
            ch("permissionMessage", c)
        })
        .collect();
    for c in &x.children {
        if c.local != "functionality" && c.local != "permissionMessage" {
            warn("drop", "config-mobile-element", &c.local);
        }
    }
    if list.is_empty() && msgs.is_empty() {
        return vec![];
    }
    let mut v = list;
    v.extend(msgs);
    vec![ch("usedMobileApplicationFunctionalities", v)]
}

fn share_types(x: &Element) -> Vec<N> {
    x.children
        .iter()
        .map(|v| {
            let mut out = Vec::new();
            for n in ["mime", "uti", "ext"] {
                if let Some(t) = v.kid_text(n).filter(|t| !t.is_empty()) {
                    out.push(tx(n, t));
                }
            }
            if let Some(pv) = v
                .kid_text("processingVariant")
                .filter(|p| !p.is_empty() && *p != "0")
            {
                let m = if pv == "1" { Some("Edit") } else { None };
                if m.is_none() {
                    warn(
                        "loss",
                        "share-processing-variant",
                        &format!("processingVariant {pv}: no EDT value known, written as is"),
                    );
                }
                out.push(tx("processingVariant", m.unwrap_or(pv)));
            }
            if v.kid_text("isCustom") == Some("true") {
                out.push(tx("isCustom", "true"));
            }
            ch("allowedIncomingShareRequestTypes", out)
        })
        .collect()
}

fn property(p: &Element, ctx: &mut Ctx) -> Vec<N> {
    let n = p.local.as_str();
    let f = lc(n);
    let chn = &p.children;
    match n {
        "Name" => return vec![tx("name", p.text.clone())],
        "DefaultInterface" => {
            if !p.text.is_empty() {
                warn(
                    "loss",
                    "configuration-default-interface",
                    &format!("{}: EDT keeps no default interface", p.text),
                );
            }
            return vec![];
        }
        "Synonym" => return localized("synonym", p),
        "UsePurposes" => {
            return p
                .children
                .iter()
                .map(|v| {
                    tx(
                        "usePurposes",
                        match v.text.as_str() {
                            "PlatformApplication" => "PersonalComputer",
                            "MobilePlatformApplication" => "MobileDevice",
                            t => t,
                        },
                    )
                })
                .collect()
        }
        "UsedMobileApplicationFunctionalities" => return mobile_functionalities(p),
        "AllowedIncomingShareRequestTypes" => return share_types(p),
        _ => {}
    }
    if n == "ShortCaption" && ctx.main_picture {
        ctx.main_picture = false;
        let mut v = vec![empty("mainSectionPicture")];
        v.extend(localized(&f, p));
        return v;
    }
    if n == "DefaultStyle" && ctx.main_picture && !p.text.is_empty() {
        ctx.main_picture = false;
        let mut v = vec![empty("mainSectionPicture")];
        v.extend(property(p, ctx));
        return v;
    }
    if n == "DefaultLanguage" {
        let mut v = if ctx.main_picture {
            vec![empty("mainSectionPicture")]
        } else {
            vec![]
        };
        if !p.text.is_empty() {
            v.push(tx(f, p.text.clone()));
        }
        return v;
    }
    if !chn.is_empty()
        && chn
            .iter()
            .all(|c| c.local == "item" && c.kid("lang").is_some())
    {
        let mut out = localized(&f, p);
        if n == "DetailedInformation" {
            if ctx.logo {
                out.push(empty("logo"));
            }
            if ctx.splash {
                out.push(empty("splash"));
            }
        }
        return out;
    }
    if !chn.is_empty() {
        return chn.iter().map(|c| tx(f.clone(), c.text.clone())).collect();
    }
    let t = &p.text;
    if !t.is_empty()
        && t != "false"
        && (default_of(n) != Some(t.as_str())
            || (ctx.extension && n == "ConfigurationExtensionCompatibilityMode"))
    {
        let is_compat = (n.ends_with("Compatibility") || n.ends_with("CompatibilityMode"))
            && n != "InterfaceCompatibilityMode";
        return vec![tx(f, if is_compat { compat(t) } else { t.clone() })];
    }
    vec![]
}

/// A language object as the configuration's own `<languages>` child: its tree,
/// renamed, without the namespace declarations.
fn inline_language(root: &Path, name: &str) -> Result<N> {
    let mut n = object::mdo_tree(root, &format!("Languages/{name}.xml"), &[])?;
    n.name = "languages".into();
    n.attrs.retain(|(k, _)| !k.starts_with("xmlns"));
    Ok(n)
}

pub fn configuration_to_edt(root: &Path, rel: &str, parts: &[String]) -> Result<Vec<u8>> {
    let d = parse::parse(&String::from_utf8_lossy(&read_file(root, rel)?))?;
    let blank = Element::default();
    let cls = d
        .children
        .iter()
        .find(|c| c.attr("uuid").is_some())
        .or(d.children.first())
        .unwrap_or(&blank);
    let props = cls.kid("Properties").unwrap_or(&blank);
    let part_set: Vec<String> = parts
        .iter()
        .map(|p| p.strip_prefix("Ext/").unwrap_or(p).to_string())
        .collect();
    let has = |s: &str| part_set.iter().any(|p| p == s);
    let mut ctx = Ctx {
        main_picture: has("MainSectionPicture.xml"),
        splash: has("Splash.xml"),
        logo: has("Logo.xml"),
        extension: props.kid_text("ObjectBelonging") == Some("Adopted"),
    };
    let contained: Vec<N> = cls
        .kid("InternalInfo")
        .into_iter()
        .flat_map(|i| i.kids_named("ContainedObject"))
        .map(|c| {
            let text = |t: &str| c.kid_text(t).unwrap_or("");
            xml! { containedObjects(classId = text("ClassId"), objectId = text("ObjectId")) {} }
        })
        .collect();
    let mut nodes: Vec<N> = Vec::new();
    let mut help_at: isize = -1;
    for p in &props.children {
        nodes.extend(property(p, &mut ctx));
        if p.local == "IncludeHelpInContents" {
            help_at = nodes.len() as isize;
        }
    }
    let at = nodes
        .iter()
        .position(|n| n.name != "name" && n.name != "synonym" && n.name != "comment")
        .unwrap_or(nodes.len());
    let nc = contained.len();
    nodes.splice(at..at, contained);
    let help = object::help_node(
        root,
        parts
            .iter()
            .find(|p| *p == "Ext/Help.xml")
            .map(String::as_str),
    )?;
    if !help.is_empty() {
        let i = if help_at < 0 {
            nodes.len()
        } else {
            (help_at as usize + nc).min(nodes.len())
        };
        nodes.splice(i..i, help);
    }
    let mut xmlns = vec![a("xmlns:mdclass", "http://g5.1c.ru/v8/dt/metadata/mdclass")];
    let rp = record_props(props);
    if rp
        .iter()
        .any(|p| p.local == "ObjectBelonging" && p.el.is_some_and(|e| e.text == "Adopted"))
    {
        let mut st = object::State {
            root: Some(root.to_path_buf()),
            obj_rel: "Configuration".into(),
            ..Default::default()
        };
        nodes.push(object::extension_node(
            "Configuration",
            &rp,
            cls.kid("InternalInfo"),
            &mut st,
            "ext",
            &[],
        ));
        let order = object::edt_order_of("Configuration");
        for n in &nodes {
            if !order.contains(&n.name) {
                warn(
                    "guess",
                    "configuration-unseen-order",
                    &format!("{}: kept in the dump's place", n.name),
                );
            }
        }
        let ranks: Vec<f64> = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| order.iter().position(|o| *o == n.name).unwrap_or(i) as f64)
            .collect();
        nodes = object::stable_sort(nodes, &ranks);
        xmlns.insert(
            0,
            a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        );
        xmlns.push(a("xmlns:mdclassExtension", object::EXT_NS));
    }
    xmlns.push(a("uuid", cls.attr("uuid").unwrap_or("undefined")));
    let mut by_tag: Vec<(&str, Vec<&str>)> = Vec::new();
    for c in cls
        .kid("ChildObjects")
        .map(|co| &co.children[..])
        .unwrap_or_default()
    {
        match by_tag.iter_mut().find(|(t, _)| *t == c.local) {
            Some((_, v)) => v.push(&c.text),
            None => by_tag.push((&c.local, vec![&c.text])),
        }
    }
    let languages = by_tag
        .iter()
        .filter(|(t, _)| *t == "Language")
        .flat_map(|(_, names)| names.iter().map(|n| inline_language(root, n)))
        .collect::<Result<Vec<N>>>()?;
    let rank = |t: &str| {
        CHILD_FEATURES
            .iter()
            .position(|(x, _)| *x == t)
            .unwrap_or(usize::MAX)
    };
    let mut features: Vec<(String, &str, &str)> = Vec::new();
    by_tag.sort_by_key(|(t, _)| rank(t));
    for (t, names) in by_tag.iter().filter(|(t, _)| *t != "Language") {
        let feature = match CHILD_FEATURES.iter().find(|(x, _)| x == t) {
            Some((_, f)) => f.to_string(),
            None => {
                warn(
                    "guess",
                    "configuration-unseen-child",
                    &format!("{t}: feature name and place not seen"),
                );
                format!("{}s", lc(t))
            }
        };
        features.extend(names.iter().map(|n| (feature.clone(), *t, *n)));
    }

    let doc = xml! {
        "mdclass:Configuration"(..xmlns) {
            ..nodes
            ..languages
            for (feature, t, n) in features {
                [feature] { format!("{t}.{n}") }
            }
        }
    };
    Ok(serialize_edt(&doc))
}
