//! EDT -> XML для корня конфигурации: Configuration.mdo -> Configuration.xml + Languages/*.xml
//! + Ext/MainSectionPicture.xml, Splash.xml, Logo.xml, Help.xml. Перенос config-rev.mjs (v8conv, MIT).
//! Значения, которые EDT опускает (false, пусто, по умолчанию), восстанавливаются по таблицам свойств.
use super::object::format_of_project;
use crate::common::fs::{read_file, strip_bom};
use crate::common::shape::lc;
use crate::common::warn::warn;
use crate::to_edt::form::compat_num;
use crate::tree::parse::{parse, Element};
use crate::tree::write::{a, el, serialize_cfg, N};
use anyhow::Result;
use std::path::Path;

type Files = Vec<(String, Vec<u8>)>;

fn text(name: &str, v: Option<&str>) -> N {
    el(name, vec![], vec![], v.filter(|v| !v.is_empty()).map(String::from))
}
fn empty(name: &str) -> N {
    el(name, vec![], vec![], None)
}
fn kt<'a>(e: &'a Element, n: &str) -> Option<&'a str> {
    e.kid(n).map(|k| k.text.as_str())
}

fn md_ns(format: &str) -> Vec<(String, String)> {
    [
        ("xmlns", "http://v8.1c.ru/8.3/MDClasses"),
        ("xmlns:app", "http://v8.1c.ru/8.2/managed-application/core"),
        ("xmlns:cfg", "http://v8.1c.ru/8.1/data/enterprise/current-config"),
        ("xmlns:cmi", "http://v8.1c.ru/8.2/managed-application/cmi"),
        ("xmlns:ent", "http://v8.1c.ru/8.1/data/enterprise"),
        ("xmlns:lf", "http://v8.1c.ru/8.2/managed-application/logform"),
        ("xmlns:style", "http://v8.1c.ru/8.1/data/ui/style"),
        ("xmlns:sys", "http://v8.1c.ru/8.1/data/ui/fonts/system"),
        ("xmlns:v8", "http://v8.1c.ru/8.1/data/core"),
        ("xmlns:v8ui", "http://v8.1c.ru/8.1/data/ui"),
        ("xmlns:web", "http://v8.1c.ru/8.1/data/ui/colors/web"),
        ("xmlns:win", "http://v8.1c.ru/8.1/data/ui/colors/windows"),
        ("xmlns:xen", "http://v8.1c.ru/8.3/xcf/enums"),
        ("xmlns:xpr", "http://v8.1c.ru/8.3/xcf/predef"),
        ("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable"),
        ("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ("version", format),
    ]
    .iter()
    .map(|(k, v)| a(k, *v))
    .collect()
}

fn ext_ns() -> Vec<(String, String)> {
    vec![
        a("xmlns", "http://v8.1c.ru/8.3/xcf/extrnprops"),
        a("xmlns:xr", "http://v8.1c.ru/8.3/xcf/readable"),
        a("xmlns:xs", "http://www.w3.org/2001/XMLSchema"),
        a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        a("version", "2.20"),
    ]
}

/// Признак EDT -> тег ChildObjects.
fn feature_tag(f: &str) -> String {
    let t = match f {
        "subsystems" => "Subsystem", "styleItems" => "StyleItem", "styles" => "Style",
        "commonPictures" => "CommonPicture", "sessionParameters" => "SessionParameter", "roles" => "Role",
        "commonTemplates" => "CommonTemplate", "filterCriteria" => "FilterCriterion",
        "commonModules" => "CommonModule", "commonAttributes" => "CommonAttribute",
        "exchangePlans" => "ExchangePlan", "xDTOPackages" => "XDTOPackage", "webServices" => "WebService",
        "httpServices" => "HTTPService", "wsReferences" => "WSReference",
        "eventSubscriptions" => "EventSubscription", "scheduledJobs" => "ScheduledJob",
        "settingsStorages" => "SettingsStorage", "functionalOptions" => "FunctionalOption",
        "functionalOptionsParameters" => "FunctionalOptionsParameter", "definedTypes" => "DefinedType",
        "commonCommands" => "CommonCommand", "commandGroups" => "CommandGroup", "constants" => "Constant",
        "commonForms" => "CommonForm", "catalogs" => "Catalog", "documents" => "Document",
        "documentNumerators" => "DocumentNumerator", "sequences" => "Sequence",
        "documentJournals" => "DocumentJournal", "enums" => "Enum", "reports" => "Report",
        "dataProcessors" => "DataProcessor", "informationRegisters" => "InformationRegister",
        "accumulationRegisters" => "AccumulationRegister",
        "chartsOfCharacteristicTypes" => "ChartOfCharacteristicTypes", "chartsOfAccounts" => "ChartOfAccounts",
        "accountingRegisters" => "AccountingRegister", "chartsOfCalculationTypes" => "ChartOfCalculationTypes",
        "calculationRegisters" => "CalculationRegister", "businessProcesses" => "BusinessProcess",
        "tasks" => "Task", "externalDataSources" => "ExternalDataSource",
        "integrationServices" => "IntegrationService", "bots" => "Bot",
        _ => {
            let mut s = f[..1].to_uppercase() + &f[1..];
            if s.ends_with('s') {
                s.pop();
            }
            return s;
        }
    };
    t.to_string()
}

/// Виды ChildObjects в порядке Конфигуратора; неизвестный вид - в конце.
pub(crate) const CHILD_ORDER: &[&str] = &[
    "Language", "Subsystem", "StyleItem", "Style", "CommonPicture", "SessionParameter", "Role", "CommonTemplate",
    "FilterCriterion", "CommonModule", "CommonAttribute", "ExchangePlan", "XDTOPackage", "WebService", "HTTPService",
    "WSReference", "WebSocketClient", "EventSubscription", "ScheduledJob", "SettingsStorage", "FunctionalOption",
    "FunctionalOptionsParameter", "DefinedType", "Bot", "CommonCommand", "CommandGroup", "Constant", "CommonForm",
    "Catalog", "Document", "DocumentNumerator", "Sequence", "DocumentJournal", "Enum", "Report", "DataProcessor",
    "InformationRegister", "AccumulationRegister", "ChartOfCharacteristicTypes", "ChartOfAccounts",
    "AccountingRegister", "ChartOfCalculationTypes", "CalculationRegister", "BusinessProcess", "Task",
    "ExternalDataSource", "IntegrationService",
];

/// Вид свойства: t текст, b булево (false), l локализованное, c совместимость, e перечисление, r список.
#[derive(Clone, Copy)]
enum K {
    T,
    B,
    L,
    C,
    E,
    R,
    Purposes,
    /// 8.5.4 ActionOnExtendedConfigurationObjectsMissing: EDT repeats the value for the four kinds of objects
    Missing,
    Mobile,
    Share,
}

/// (имя, вид, по умолчанию, только 8.5)
const PROPS: &[(&str, K, Option<&str>, bool)] = &[
    ("Name", K::T, None, false), ("Synonym", K::L, None, false), ("Comment", K::T, None, false),
    ("NamePrefix", K::T, None, false), ("ConfigurationExtensionCompatibilityMode", K::C, Some("Version8_5_1"), false),
    ("DefaultRunMode", K::T, None, false), ("UsePurposes", K::Purposes, None, false), ("ScriptVariant", K::T, None, false),
    ("DefaultRoles", K::R, None, false), ("Vendor", K::T, None, false), ("Version", K::T, None, false),
    ("UpdateCatalogAddress", K::T, None, false), ("IncludeHelpInContents", K::B, None, false),
    ("UseManagedFormInOrdinaryApplication", K::B, None, false), ("UseOrdinaryFormInManagedApplication", K::B, None, false),
    ("AdditionalFullTextSearchDictionaries", K::R, None, false), ("CommonSettingsStorage", K::T, None, false),
    ("ReportsUserSettingsStorage", K::T, None, false), ("ReportsVariantsStorage", K::T, None, false),
    ("FormDataSettingsStorage", K::T, None, false), ("DynamicListsUserSettingsStorage", K::T, None, false),
    ("URLExternalDataStorage", K::T, None, false), ("Content", K::R, None, false), ("DefaultReportForm", K::T, None, false),
    ("DefaultReportVariantForm", K::T, None, false), ("DefaultReportSettingsForm", K::T, None, false),
    ("DefaultReportAppearanceTemplate", K::T, None, false), ("DefaultDynamicListSettingsForm", K::T, None, false),
    ("DefaultSearchForm", K::T, None, false), ("DefaultDataHistoryChangeHistoryForm", K::T, None, false),
    ("DefaultDataHistoryVersionDataForm", K::T, None, false), ("DefaultDataHistoryVersionDifferencesForm", K::T, None, false),
    ("DefaultCollaborationSystemUsersChoiceForm", K::T, None, false), ("RequiredMobileApplicationPermissions", K::R, None, false),
    ("UsedMobileApplicationFunctionalities", K::Mobile, None, false), ("StandaloneConfigurationRestrictionRoles", K::R, None, false),
    ("MobileApplicationURLs", K::R, None, false), ("AllowedIncomingShareRequestTypes", K::Share, None, false),
    ("MainClientApplicationWindowInterfaceVariant", K::E, Some("NavigationLeft"), true),
    ("ClientApplicationTheme", K::E, Some("Auto"), true), ("MainClientApplicationWindowMode", K::E, Some("Normal"), false),
    ("ClientApplicationWindowsOpenVariant", K::E, Some("OpenDataInTabs"), true), ("DefaultInterface", K::T, None, false),
    ("Caption", K::L, None, true), ("ShortCaption", K::L, None, true), ("DefaultStyle", K::T, None, false),
    ("DefaultLanguage", K::T, None, false), ("BriefInformation", K::L, None, false), ("DetailedInformation", K::L, None, false),
    ("Copyright", K::L, None, false), ("VendorInformationAddress", K::L, None, false),
    ("ConfigurationInformationAddress", K::L, None, false), ("DataLockControlMode", K::E, Some("Automatic"), false),
    ("ObjectAutonumerationMode", K::T, None, false), ("ModalityUseMode", K::E, Some("Use"), false),
    ("SynchronousPlatformExtensionAndAddInCallUseMode", K::E, Some("Use"), false),
    ("InterfaceCompatibilityMode", K::E, Some("Taxi"), false), ("Version85InterfaceMigrationMode", K::E, Some("DontUse"), true),
    ("DatabaseTablespacesUseMode", K::E, Some("DontUse"), false), ("CompatibilityMode", K::C, None, false),
    ("DefaultConstantsForm", K::T, None, false),
];

/// Свойства корня расширения. Особые умолчания: "base" - свойство пишется, если оно есть; "v85" - только формат 2.21.
const EXT_PROPS: &[(&str, K, Option<&str>)] = &[
    ("ObjectBelonging", K::T, None), ("Name", K::T, None), ("Synonym", K::L, None), ("Comment", K::T, None),
    ("ConfigurationExtensionPurpose", K::E, Some("Patch")),
    // 8.5.4 (2.22): written when the project has them
    ("ActionOnConfigurationObjectMissing", K::T, Some("base")),
    ("KeepMappingToExtendedConfigurationObjectsByIDs", K::B, None),
    ("DefaultExtensionPropertyCheckAction", K::T, Some("base")),
    ("TypeReductionByConfigurationExtensionMode", K::T, Some("base")),
    ("ActionOnExtendedConfigurationObjectsMissing", K::Missing, Some("base")),
    ("NamePrefix", K::T, None), ("ConfigurationExtensionCompatibilityMode", K::C, Some("Version8_5_1")),
    ("DefaultRunMode", K::T, Some("base")), ("UsePurposes", K::Purposes, None), ("ScriptVariant", K::T, None),
    ("DefaultRoles", K::R, Some("base")), ("Vendor", K::T, None), ("Version", K::T, None),
    ("Caption", K::L, Some("v85")), ("ShortCaption", K::L, Some("v85")), ("DefaultLanguage", K::T, Some("base")),
    ("BriefInformation", K::L, None), ("DetailedInformation", K::L, None), ("Copyright", K::L, None),
    ("VendorInformationAddress", K::L, None), ("ConfigurationInformationAddress", K::L, None),
    ("InterfaceCompatibilityMode", K::E, Some("base")),
];

const MOBILE: &[&str] = &[
    "Biometrics", "Location", "BackgroundLocation", "BluetoothPrinters", "WiFiPrinters", "Contacts", "Calendars",
    "PushNotifications", "LocalNotifications", "InAppPurchases", "PersonalComputerFileExchange", "Ads", "NumberDialing",
    "CallProcessing", "CallLog", "AutoSendSMS", "ReceiveSMS", "SMSLog", "Camera", "Microphone", "MusicLibrary",
    "PictureAndVideoLibraries", "AudioPlaybackAndVibration", "BackgroundAudioPlaybackAndVibration", "InstallPackages",
    "OSBackup", "ApplicationUsageStatistics", "BarcodeScanning", "BackgroundAudioRecording", "AllFilesAccess",
    "Videoconferences", "NFC", "DocumentScanning", "SpeechToText", "Geofences", "IncomingShareRequests",
    "AllIncomingShareRequestsTypesProcessing", "TextToSpeech",
];

fn localized(name: &str, items: &[&Element]) -> N {
    el(
        name,
        vec![],
        items
            .iter()
            .map(|i| {
                el(
                    "v8:item",
                    vec![],
                    vec![
                        text("v8:lang", Some(kt(i, "key").unwrap_or(""))),
                        text("v8:content", Some(kt(i, "value").unwrap_or(""))),
                    ],
                    None,
                )
            })
            .collect(),
        None,
    )
}

fn compat(v: &str) -> String {
    if !v.is_empty() && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        format!("Version{}", v.replace('.', "_"))
    } else {
        v.to_string()
    }
}

fn share_variant(v: Option<&str>) -> String {
    match v {
        None => "0".into(),
        Some("Edit") => "1".into(),
        Some(v) if v.bytes().all(|b| b.is_ascii_digit()) && !v.is_empty() => v.into(),
        Some(v) => {
            warn("loss", "share-processing-variant", &format!("processingVariant {v}: номер выгрузки неизвестен, записан 0"));
            "0".into()
        }
    }
}

fn property(name: &str, kind: K, def: Option<&str>, edt: &Element) -> N {
    let l = lc(name);
    let es: Vec<&Element> = edt.kids_named(&l).collect();
    let e0 = es.first().copied();
    match kind {
        K::L => localized(name, &es),
        K::Missing => el(
            name,
            vec![],
            ["AdoptedObject", "NotifiedObject", "CheckedObject", "ExtendedObject"]
                .iter()
                .zip(es.iter())
                .map(|(k, e)| text(&format!("xr:{k}"), Some(e.text.as_str())))
                .collect(),
            None,
        ),
        K::Purposes => el(
            name,
            vec![],
            es.iter()
                .map(|e| {
                    let v = match e.text.as_str() {
                        "PersonalComputer" => "PlatformApplication",
                        "MobileDevice" => "MobilePlatformApplication",
                        t => t,
                    };
                    el("v8:Value", vec![a("xsi:type", "app:ApplicationUsePurpose")], vec![], Some(v.into()))
                })
                .collect(),
            None,
        ),
        K::R => el(
            name,
            vec![],
            es.iter()
                .map(|e| el("xr:Item", vec![a("xsi:type", "xr:MDObjectRef")], vec![], Some(e.text.clone())))
                .collect(),
            None,
        ),
        K::Mobile => {
            let list: Vec<&Element> = e0.map(|e| e.children.iter().collect()).unwrap_or_default();
            let on: Vec<&str> = list
                .iter()
                .filter(|e| e.local == "functionality" && kt(e, "use") == Some("true"))
                .map(|e| kt(e, "functionality").unwrap_or("Biometrics"))
                .collect();
            let mut kids: Vec<N> = MOBILE
                .iter()
                .map(|n| {
                    el(
                        "app:functionality",
                        vec![],
                        vec![
                            text("app:functionality", Some(n)),
                            text("app:use", Some(if on.contains(n) { "true" } else { "false" })),
                        ],
                        None,
                    )
                })
                .collect();
            for m in list.iter().filter(|e| e.local == "permissionMessage") {
                let d: Vec<&Element> = m.kids_named("description").collect();
                kids.push(el(
                    "app:permissionMessage",
                    vec![],
                    vec![
                        text("app:permission", Some(kt(m, "permission").unwrap_or("Biometrics"))),
                        localized("app:description", &d),
                    ],
                    None,
                ));
            }
            el(name, vec![], kids, None)
        }
        K::Share => el(
            name,
            vec![],
            es.iter()
                .map(|e| {
                    el(
                        "v8:Value",
                        vec![a("xsi:type", "app:AllowedIncomingShareRequestType")],
                        vec![
                            text("app:mime", Some(kt(e, "mime").unwrap_or(""))),
                            text("app:uti", Some(kt(e, "uti").unwrap_or(""))),
                            text("app:ext", Some(kt(e, "ext").unwrap_or(""))),
                            el(
                                "app:processingVariant",
                                vec![a("xsi:type", "xs:decimal")],
                                vec![],
                                Some(share_variant(kt(e, "processingVariant"))),
                            ),
                            text("app:isCustom", Some(kt(e, "isCustom").unwrap_or("false"))),
                        ],
                        None,
                    )
                })
                .collect(),
            None,
        ),
        K::B => text(name, Some(e0.map_or("false", |e| e.text.as_str()))),
        K::E => text(name, e0.map(|e| e.text.as_str()).or(def)),
        K::C => match e0 {
            Some(e) => text(name, Some(&compat(&e.text))),
            None => text(name, Some(def.unwrap_or(""))),
        },
        K::T => text(name, Some(e0.map_or("", |e| e.text.as_str()))),
    }
}

fn extension_props(edt: &Element, ext: &Element, v85: bool) -> Vec<N> {
    let has = |n: &str| edt.kid(&lc(n)).is_some() || ext.kid(&lc(n)).is_some();
    if has("DefaultRunMode") && !has("DefaultRoles") {
        warn("loss", "cfg-ext-empty-default-roles", "EDT не хранит пустой DefaultRoles: не записан, как в 18 из 23 выгрузок");
    }
    EXT_PROPS
        .iter()
        .filter(|(n, _, d)| (*d != Some("base") || has(n)) && (*d != Some("v85") || v85) && !(*n == "UsePurposes" && !has(n)))
        .map(|(n, k, d)| {
            let def = match *d {
                Some("base") => (*n == "InterfaceCompatibilityMode").then_some("Taxi"),
                Some("v85") => None,
                other => other,
            };
            property(n, *k, def, edt)
        })
        .collect()
}

const EXT_STATES: &[&str] = &["ManagedApplicationModule", "SessionModule", "ExternalConnectionModule", "OrdinaryApplicationModule"];

fn extension_states(ext: &Element) -> Vec<N> {
    let state = |p: &str| el("xr:PropertyState", vec![], vec![text("xr:Property", Some(p)), text("xr:State", Some("Extended"))], None);
    let extended = |p: &str| kt(ext, &lc(p)) == Some("Extended");
    let mut out: Vec<N> = EXT_STATES.iter().filter(|p| extended(p)).map(|p| state(p)).collect();
    warn("loss", "cfg-ext-command-interface", "EDT не хранит состояние командных интерфейсов: записано Extended, как в большинстве выгрузок");
    out.push(state("CommandInterface"));
    if extended("HomePageWorkArea") {
        out.push(state("HomePageWorkArea"));
    }
    out.push(state("MainSectionCommandInterface"));
    if extended("Logo") {
        out.push(state("Logo"));
    }
    out
}

fn language_xml(l: &Element, format: &str) -> Vec<u8> {
    let uuid = l.attr("uuid").unwrap_or("");
    let body = if kt(l, "objectBelonging") == Some("Adopted") {
        let mut props = vec![
            text("ObjectBelonging", Some("Adopted")),
            text("Name", Some(kt(l, "name").unwrap_or(""))),
            text("Comment", Some(kt(l, "comment").unwrap_or(""))),
        ];
        if let Some(x) = l.attr("extendedConfigurationObject") {
            props.push(text("ExtendedConfigurationObject", Some(x)));
        }
        if let Some(x) = kt(l, "actionOnConfigurationObjectMissing") {
            props.push(text("ActionOnConfigurationObjectMissing", Some(x)));
        }
        if let Some(c) = kt(l, "languageCode") {
            props.push(text("LanguageCode", Some(c)));
        }
        el("Language", vec![a("uuid", uuid)], vec![empty("InternalInfo"), el("Properties", vec![], props, None)], None)
    } else {
        let syn: Vec<&Element> = l.kids_named("synonym").collect();
        let props = vec![
            text("Name", Some(kt(l, "name").unwrap_or(""))),
            localized("Synonym", &syn),
            text("Comment", Some(kt(l, "comment").unwrap_or(""))),
            text("LanguageCode", Some(kt(l, "languageCode").unwrap_or(""))),
        ];
        el("Language", vec![a("uuid", uuid)], vec![el("Properties", vec![], props, None)], None)
    };
    serialize_cfg(&mut el("MetaDataObject", md_ns(format), vec![body], None))
}

fn ext_picture(file: &str) -> Vec<u8> {
    serialize_cfg(&mut el(
        "ExtPicture",
        ext_ns(),
        vec![el("Picture", vec![], vec![text("xr:Abs", Some(file)), text("xr:LoadTransparent", Some("false"))], None)],
        None,
    ))
}

pub fn configuration(src: &Path, rel: &str) -> Result<Files> {
    let b = read_file(src, rel)?;
    let edt = parse(&String::from_utf8_lossy(strip_bom(&b)))?;
    let mut files: Files = Vec::new();
    let mut info: Vec<N> = edt
        .kids_named("containedObjects")
        .map(|c| {
            el(
                "xr:ContainedObject",
                vec![],
                vec![text("xr:ClassId", c.attr("classId")), text("xr:ObjectId", c.attr("objectId"))],
                None,
            )
        })
        .collect();
    let ext = if kt(&edt, "objectBelonging") == Some("Adopted") { edt.kid("extension") } else { None };
    if let Some(ext) = ext {
        info.extend(extension_states(ext));
    }
    let mut nodes = Vec::new();
    if !info.is_empty() {
        nodes.push(el("InternalInfo", vec![], info, None));
    }
    let mode = kt(&edt, "compatibilityMode").unwrap_or("");
    let num = if mode.split('.').count() == 3 && mode.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) {
        compat_num(mode)
    } else {
        8003027
    };
    let format = format_of_project(src, num);
    let v85 = format.as_str() >= "2.21";
    let props = match ext {
        Some(ext) => extension_props(&edt, ext, v85),
        None => PROPS
            .iter()
            .filter(|(_, _, _, m)| !m || v85)
            .map(|(n, k, d, _)| property(n, *k, *d, &edt))
            .collect(),
    };
    nodes.push(el("Properties", vec![], props, None));

    let mut child = Vec::new();
    for l in edt.kids_named("languages") {
        let name = kt(l, "name").unwrap_or("").to_string();
        child.push(text("Language", Some(&name)));
        files.push((format!("Languages/{name}.xml"), language_xml(l, &format)));
    }
    let known: Vec<String> = PROPS
        .iter()
        .map(|p| lc(p.0))
        .chain(EXT_PROPS.iter().map(|p| lc(p.0)))
        .chain(["extension".to_string()])
        .collect();
    const SKIP: &[&str] = &["languages", "containedObjects", "mainSectionPicture", "splash", "logo", "help"];
    for c in &edt.children {
        let f = c.local.as_str();
        if known.iter().any(|k| k == f) || SKIP.contains(&f) {
            continue;
        }
        let name = c.text.split_once('.').map_or(c.text.as_str(), |(_, n)| n);
        child.push(text(&feature_tag(f), Some(name)));
    }
    let rank = |t: &str| CHILD_ORDER.iter().position(|x| *x == t).unwrap_or(CHILD_ORDER.len());
    child.sort_by_key(|n| rank(&n.name));
    nodes.push(el("ChildObjects", vec![], child, None));
    let root = el(
        "MetaDataObject",
        md_ns(&format),
        vec![el("Configuration", vec![a("uuid", edt.attr("uuid").unwrap_or(""))], nodes, None)],
        None,
    );
    files.insert(0, ("Configuration.xml".into(), serialize_cfg(&mut { root })));
    let pic_file = |n: &str| -> String {
        let d = src.join("Configuration");
        let found = std::fs::read_dir(&d).ok().and_then(|rd| {
            let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names.into_iter().find(|x| x.starts_with(&format!("{n}.")))
        });
        format!("Picture.{}", found.map_or("png".to_string(), |f| f[n.len() + 1..].to_string()))
    };
    for (k, n) in [("mainSectionPicture", "MainSectionPicture"), ("logo", "Logo"), ("splash", "Splash")] {
        if edt.kid(k).is_some() {
            files.push((format!("Ext/{n}.xml"), ext_picture(&pic_file(n))));
        }
    }
    if let Some(help) = edt.kid("help") {
        let mut ns = ext_ns();
        ns.remove(1);
        files.push((
            "Ext/Help.xml".into(),
            serialize_cfg(&mut el(
                "Help",
                ns,
                help.kids_named("pages").map(|p| text("Page", Some(kt(p, "lang").unwrap_or("")))).collect(),
                None,
            )),
        ));
    }
    Ok(files)
}
