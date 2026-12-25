//! The build of a configuration or extension: the objects, their members and streams, the root record,
//! configinfo and the container (v8conv web/v8-cf-build.js buildConfiguration, objectStream, recordFor,
//! writeMembers, rootStream, pack).
use crate::br;
use super::ctx::{Ctx, Files, Opts};
use super::data::r;
use super::props::*;
use super::record::*;
use super::rules::*;
use super::tree::*;
use crate::container::format::{deflate, Container, Entry};
use crate::to_bin::brace::{self, s, B};
use crate::to_bin::values::{attr, kid, kids, pattern, t};
use crate::tree::parse::{self as xml, Element};
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::HashMap;

pub const CONFIG_PROPS: &str = "9cd510cd-abfc-11d4-9434-004095e12fc7";
const MEMBER_COMMAND_CLASS: &str = "078a6af8-d22c-4248-9c33-7e90075a3d2c";

pub struct Obj {
    pub kind: String,
    pub name: String,
    pub id: String,
    pub src: String,
    pub file: String,
}

fn parse_el(src: &str, tag: &str) -> Option<Element> {
    let doc = xml::parse(src).ok()?;
    if doc.local == tag {
        return Some(doc);
    }
    doc.children.into_iter().find(|c| c.local == tag)
}

fn stream_bytes(text: &str) -> Vec<u8> {
    let mut b = vec![0xef, 0xbb, 0xbf];
    b.extend_from_slice(text.as_bytes());
    b
}

/// A style item an extension names but does not adopt (`style:ПоясняющийТекст`): the base configuration's. Its uuid
/// is not in the extension; the style items of the standard subsystems library (БСП) have the same uuid in every
/// configuration built on it (`data/bsp-style-items.json`, taken from УТ 11), so the reference is written with it
/// (a guess, reported), not dropped.
pub(crate) fn base_style(n: &str) -> Option<String> {
    static T: std::sync::LazyLock<HashMap<String, String>> =
        std::sync::LazyLock::new(|| serde_json::from_str(include_str!("../../../data/bsp-style-items.json")).unwrap_or_default());
    let id = T.get(n)?.clone();
    crate::common::warn::warn("guess", "cfe-base-style-from-bsp", &format!("style:{n} — элемент стиля основной конфигурации: uuid {id}, как в БСП"));
    Some(id)
}

pub fn is_group(v: &B) -> bool {
    let Some(l) = v.list() else { return false };
    l.len() >= 2 && is_uuid(tok(&l[0])) && is_digits(tok(&l[1])) && tok(&l[1]).parse::<usize>().ok() == Some(l.len() - 2)
}

fn dir_of(kind: &str) -> Option<&'static str> {
    r(&["dirs", kind]).as_str()
}

/// The configuration or extension built from its XML export.
pub fn build_configuration(files: &Files, opts: &Opts) -> Result<(Container, Vec<String>)> {
    let cfg_src = files.get("Configuration.xml").ok_or_else(|| anyhow!("Нет Configuration.xml"))?.text();
    let cfg_doc = xml::parse(&cfg_src)?;
    let cfg_el = cfg_doc.kid("Configuration").ok_or_else(|| anyhow!("Нет Configuration.xml"))?;
    let cprops = kid(Some(cfg_el), "Properties");
    let ext = kid(cprops, "ConfigurationExtensionPurpose").is_some() || kid(cprops, "ObjectBelonging").is_some();
    let profile = opts.format.clone();
    let fmt = if profile == "854" { "85".to_string() } else { profile.clone() };
    let trace = std::env::var_os("EDTCONV_TRACE").is_some();
    let t0 = std::time::Instant::now();
    let lap = |what: &str| {
        if trace {
            eprintln!("trace: {what} {:.2} s, {}", t0.elapsed().as_secs_f64(), crate::common::rss_trace());
        }
    };
    let mut ctx = Ctx {
        fmt: fmt.clone(),
        profile: profile.clone(),
        ext,
        release: opts.release,
        events_by_id: opts.events_by_id,
        files,
        streams: Vec::new(),
        packed: Vec::new(),
        notes: Vec::new(),
        ids: Default::default(),
        names: Default::default(),
        types: Default::default(),
        own_types: Default::default(),
        ref_of: Default::default(),
        ref_defined: Default::default(),
        record_set_types: Default::default(),
        master_dimensions: Default::default(),
        predefined_ids: Default::default(),
        design_refs: None,
        form_shared: None,
        import_extension_xml: ext,
        fresh_metadata_import: true,
        fresh_extension_import: ext,
        version: String::new(),
        config_compatibility: 0,
        row_number_compatibility: 0,
        declared_compatibility: 0,
        configuration_id: attr(cfg_el, "uuid").map(|u| u.to_lowercase()),
        default_extension_language: None,
        cur_kind: String::new(),
        cur_full: String::new(),
        form_catalog_hierarchy: None,
        form_document_posting: None,
        has_dynamic_list_server_state: false,
        help_pending: Vec::new(),
        member_ids: HashMap::new(),
    };
    std::sync::Arc::make_mut(&mut ctx.own_types).insert("cfg:AnyRef".into(), "280f5f0e-9c8a-49cc-bf6d-4d296cc17a63".into());
    std::sync::Arc::make_mut(&mut ctx.own_types).insert("cfg:AnyIBRef".into(), "280f5f0e-9c8a-49cc-bf6d-4d296cc17a63".into());
    let mut declarations: Vec<(String, String)> = Vec::new();
    for o in kid(Some(cfg_el), "ChildObjects").map(|c| c.children.iter().collect::<Vec<_>>()).unwrap_or_default() {
        let kind = o.local.clone();
        let name = o.text.trim().to_string();
        if dir_of(&kind).is_none() {
            ctx.note(format!("Неизвестный вид объекта {kind}.{name}"));
        } else if kind == "Queue" && profile != "854" {
            ctx.note(format!("Queue.{name}: требуется формат XML 2.22"));
        } else {
            declarations.push((kind, name));
        }
    }
    // compatibility: the version in configinfo
    let compat = |s: &str| -> Option<u32> {
        let re = crate::re!(r"^Version(\d+)_(\d+)_(\d+)$");
        let m = re.captures(s)?;
        Some(m[1].parse::<u32>().ok()? * 10000 + m[2].parse::<u32>().ok()? * 100 + m[3].parse::<u32>().ok()?)
    };
    let ext_mode = t(cprops, "ConfigurationExtensionCompatibilityMode");
    // a configuration saves its own compatibility mode as the version, an extension the extensions' one
    let own_mode = t(cprops, "CompatibilityMode");
    let cm = if ext && !ext_mode.is_empty() || own_mode.is_empty() { compat(&ext_mode) } else { compat(&own_mode) };
    let config_mode = compat(&t(cprops, "CompatibilityMode"));
    ctx.config_compatibility = config_mode.unwrap_or(0);
    if !ext && profile == "854" && kid(cprops, "CompatibilityMode").is_none() {
        ctx.config_compatibility = 80504;
    }
    ctx.version = cm.map(|v| v.to_string()).unwrap_or_else(|| "80327".into());
    // the 8.5.4 export is read back as such only from a version of 8.5.4 (the root keeps the 8.5 record)
    if profile == "854" && ctx.version.parse::<u32>().unwrap_or(0) < 80504 {
        ctx.version = "80504".into();
    }
    ctx.row_number_compatibility = if ext { cm.unwrap_or(0) } else { ctx.config_compatibility };
    ctx.declared_compatibility = if ctx.config_compatibility > 0 { ctx.config_compatibility } else { cm.unwrap_or(0) };
    let any_ib = files.iter().any(|(k, d)| k.ends_with(".xml") && !k.contains("/Ext/") && d.is_text() && d.text().contains("cfg:AnyIBRef"));
    if any_ib && ctx.version.parse::<u32>().unwrap_or(0) < 80324 {
        ctx.version = "80324".into();
    } else if cm.is_none() && !any_ib && files.iter().any(|(k, d)| k.ends_with(".xml") && d.is_text() && d.text().contains("cfg:AnyRef<")) {
        ctx.version = "80323".into();
    }
    // the platform's types the unpack names
    if let Some(pt) = r(&["platformTypes"]).as_object() {
        for (id, v) in pt {
            if let Some(n) = v.get(1).and_then(Value::as_str) {
                std::sync::Arc::make_mut(&mut ctx.own_types).entry(n.to_string()).or_insert_with(|| id.clone());
            }
        }
    }
    lap("start");
    // pass 1: the objects, their names and generated types
    let mut objects: Vec<Obj> = Vec::new();
    let mut descriptor_ids: HashMap<String, String> = HashMap::new();
    if let Some(u) = attr(cfg_el, "uuid") {
        descriptor_ids.insert(u.to_lowercase(), "Configuration".into());
    }
    for (kind, name) in &declarations {
        let dir = dir_of(kind).unwrap();
        let path = format!("{dir}/{name}.xml");
        let Some(input) = files.get(&path) else {
            ctx.note(format!("Нет файла {path}"));
            continue;
        };
        let src = input.text();
        let Some(el) = parse_el(&src, kind) else {
            ctx.note(format!("В {path} нет элемента {kind}"));
            continue;
        };
        let full = format!("{kind}.{name}");
        if !register_descriptor(&mut ctx, &full, &el, &path, Some(name), &mut descriptor_ids) {
            continue;
        }
        objects.push(Obj { kind: kind.clone(), name: name.clone(), id: attr(&el, "uuid").unwrap_or("").to_string(), src: src.clone(), file: path.clone() });
        named(&mut ctx, &full, &el, &format!("{dir}/{name}"));
        if kind == "InformationRegister" {
            let dims: Vec<String> = kids(kid(Some(&el), "ChildObjects"), "Dimension")
                .iter()
                .map(|d| kid(Some(d), "Properties"))
                .filter(|p| t(*p, "Master") == "true")
                .map(|p| t(p, "Name"))
                .collect();
            std::sync::Arc::make_mut(&mut ctx.master_dimensions).insert(full.clone(), dims);
        }
        if matches!(kind.as_str(), "Catalog" | "ChartOfCharacteristicTypes" | "ChartOfAccounts" | "ChartOfCalculationTypes") {
            if let Some(p) = files.get(&format!("{dir}/{name}/Ext/Predefined.xml")) {
                if let Ok(doc) = xml::parse(&p.text()) {
                    fn index(ctx: &mut Ctx, parent: &Element, full: &str) {
                        for item in kids(Some(parent), "Item") {
                            let n = t(Some(item), "Name");
                            if let Some(id) = attr(item, "id").filter(|i| is_uuid(i)) {
                                if !n.is_empty() {
                                    std::sync::Arc::make_mut(&mut ctx.predefined_ids).insert(format!("{full}.{n}"), id.to_string());
                                }
                            }
                            if let Some(c) = item.kid("ChildItems") {
                                index(ctx, c, full);
                            }
                        }
                    }
                    index(&mut ctx, &doc, &full);
                }
            }
        }
    }
    let cfg_name = t(cprops, "Name");
    if let Some(u) = attr(cfg_el, "uuid") {
        std::sync::Arc::make_mut(&mut ctx.ids).set(&format!("Configuration.{cfg_name}"), u);
        std::sync::Arc::make_mut(&mut ctx.names).insert(u.to_string(), format!("Configuration.{cfg_name}"));
    }
    if ctx.fresh_extension_import {
        ctx.default_extension_language = objects.iter().find(|o| o.kind == "Language").map(|o| o.id.clone());
    }
    lap("pass 1");
    if trace {
        eprintln!("trace:   maps ids {} names {} types {} own {} ref_of {} ref_def {} rst {} masters {} predefined {}", ctx.ids.map.len(), ctx.names.len(), ctx.types.len(), ctx.own_types.len(), ctx.ref_of.len(), ctx.ref_defined.len(), ctx.record_set_types.len(), ctx.master_dimensions.len(), ctx.predefined_ids.len());
    }
    let mut slow: Vec<(f64, String)> = Vec::new();
    let threads = crate::common::threads(16);
    // A configuration's objects are built on all cores: each one only reads what the first pass gathered, so a
    // copy of the context per thread gives the same streams; they are put back in the objects' order. An
    // extension stays on one (small, and its borrowed objects fill caches with notes once).
    if !ctx.ext && objects.len() >= crate::common::parallel_min() && threads > 1 && std::env::var_os("EDTCONV_SERIAL").is_none() {
        design_refs(&mut ctx);
        form_shared(&mut ctx);
        slow = objects_parallel(&mut ctx, &objects, threads);
    } else {
        for o in &objects {
            let to = std::time::Instant::now();
            let Some(el) = parse_el(&o.src, &o.kind) else { continue };
            if let Some(tree) = object_stream(&mut ctx, o, &el) {
                emit(&mut ctx, &o.id, &tree);
            }
            // a configuration on one thread: compressed at once too, as the object threads do (ST-38b; an extension
            // keeps its order of streams for configinfo, so it is compressed at the end)
            if !ctx.ext {
                let raw = std::mem::take(&mut ctx.streams);
                ctx.packed.extend(raw.into_iter().map(|(n, b)| (n, deflate(&b))));
            }
            slow.push((to.elapsed().as_secs_f64(), format!("{}.{}", o.kind, o.name)));
        }
    }
    lap("objects");
    if trace {
        eprintln!("trace:   forms {:.2} s", FORM_NANOS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e9);
    }
    if trace {
        slow.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (t, n) in slow.iter().take(15) {
            eprintln!("trace:   {t:.3} s {n}");
        }
    }
    // the root record
    let root = root_stream(&mut ctx, cfg_el, &cfg_src, &objects).ok_or_else(|| anyhow!(ctx.notes.last().cloned().unwrap_or_default()))?;
    let root_id = attr(cfg_el, "uuid").unwrap_or("").to_string();
    emit(&mut ctx, &root_id, &root);
    let props_id = kids(kid(Some(cfg_el), "InternalInfo"), "ContainedObject")
        .iter()
        .find(|c| t(Some(c), "ClassId") == CONFIG_PROPS)
        .map(|c| t(Some(c), "ObjectId"))
        .unwrap_or_else(|| root_id.clone());
    write_modules(&mut ctx, "Configuration", &props_id, "");
    write_help(&mut ctx, &format!("{props_id}.3"), "Ext/");
    for (suffix, file) in [("4", "ParentConfigurations.bin"), ("10", "MobileClientSignature.bin")] {
        if let Some(d) = files.get(&format!("Ext/{file}")) {
            ctx.streams.push((format!("{props_id}.{suffix}"), d.bytes()));
        }
    }
    let root_files: [(&str, &str); 3] = [("8", "Ext/HomePageWorkArea.xml"), ("b", "Ext/ClientApplicationInterface.xml"), ("f", "Ext/StandaloneConfigurationContent.bin")];
    for (suffix, file) in root_files {
        let Some(src) = ctx.file_str(file) else { continue };
        let v = match suffix {
            "8" => super::root_ext::home_page(&mut ctx, &src),
            "b" => super::root_ext::client_interface(&src),
            _ => super::root_ext::standalone(&ctx, &src),
        };
        match v {
            Some(v) => ctx.streams.push((format!("{props_id}.{suffix}"), stream_bytes(&brace::write(&v)))),
            None => ctx.note(format!("{file}: не собирается")),
        }
    }
    for (suffix, what) in [("1", "Logo"), ("2", "Splash"), ("c", "MainSectionPicture")] {
        picture_file_stream(&mut ctx, &format!("{props_id}.{suffix}"), "Ext/", what, "Configuration");
    }
    write_command_interface(&mut ctx, &format!("{props_id}.9"), "Ext/MainSectionCommandInterface.xml");
    write_command_interface(&mut ctx, &format!("{props_id}.a"), "Ext/CommandInterface.xml");
    lap("root");
    write_pending_help(&mut ctx);
    let r = pack(&mut ctx, &root_id);
    lap("pack");
    r
}

pub(super) fn emit(ctx: &mut Ctx, name: &str, tree: &B) {
    if ctx.skeleton_release() <= 25 {
        let mut t = tree.clone();
        release_825(&mut t);
        ctx.streams.push((name.to_string(), stream_bytes(&brace::write(&t))));
        return;
    }
    ctx.streams.push((name.to_string(), stream_bytes(&brace::write(tree))));
}

/// The order ibcmd 8.3.25 keeps the property states of a name block in (the same for every kind):
/// learned from its records, applied when every state of a block is listed here.
const STATE_ORDER_825: [&str; 20] = [
    "4b2a2bcf-a845-41ba-a03d-05b09a2c6c11", // Language.LanguageCode
    "15e3462b-bc9b-40cd-9d9f-dc0922f84560", // Configuration.DefaultLanguage
    "da648ef9-2f12-418f-8e2f-8956bc10a66f", // Configuration.UsePurposes
    "9dfcabbf-6a7a-48aa-8721-df5e78b367c6", // Configuration.MainSectionCommandInterface
    "6a447e3f-d9d7-4c97-a239-87e3fe6d8055", // Configuration.DefaultRoles
    "c6c6cdec-9de1-431f-b17a-e442eebf86c1", // Configuration.DefaultRunMode
    "d22e852a-cf8a-4f77-8ccb-3548e7792bea", // Configuration.ManagedApplicationModule
    "7f676314-716a-4d54-8335-a71a3857b21c", // Configuration.CommandInterface
    "cbd1f1ed-72d3-4da3-bd02-c643d9595b7d", // Configuration.InterfaceCompatibilityMode
    "d5963243-262e-4398-b4d7-fb16d06484f6", // CommonModule.Module
    "07ddee68-6fc0-4b88-9616-7792446d12b8", // CommonModule.ReturnValuesReuse
    "c474bab9-d13a-4fbd-bfb0-9214d6dc2fde", // CommonModule.ServerCall
    "436af77a-e846-4084-818b-740a3378518e", // CommonModule.ClientOrdinaryApplication
    "7dbb2bc7-6bae-4b81-91cb-681317272a0b", // CommonModule.Global
    "9f36fd70-4bf4-47f6-b235-935f73aab43f", // AccumulationRegister.RecordSetModule
    "9595ddd6-e72c-47ad-a156-672db811628c", // ExtendedConfigurationObject
    "74ce8a02-abd2-46a6-8544-8cfbb4e8c6e0", // CommonModule.ClientManagedApplication
    "6275a02e-96f0-4347-975a-2d661e6a0675", // CommonModule.Server
    "d12660a6-7298-4ae2-a332-b95a6459a280", // CommonModule.ExternalConnection
    "bd533460-4001-11d6-a3c7-0050bae0a776", // AccumulationRegister.RegisterType
];

fn order_states_825(nb: &mut [B]) {
    let n: usize = tok(&nb[6]).parse().unwrap_or(0);
    if nb.len() < 7 + 2 * n {
        return;
    }
    let rank = |id: &str| STATE_ORDER_825.iter().position(|x| *x == id);
    let mut pairs: Vec<(usize, B, B)> = Vec::with_capacity(n);
    for k in 0..n {
        let Some(r) = rank(tok(&nb[7 + 2 * k])) else { return };
        pairs.push((r, nb[7 + 2 * k].clone(), nb[8 + 2 * k].clone()));
    }
    pairs.sort_by_key(|p| p.0);
    for (k, (_, id, state)) in pairs.into_iter().enumerate() {
        nb[7 + 2 * k] = id;
        nb[8 + 2 * k] = state;
    }
}

/// The cells 8.3.25 writes newer than the learned records: every name block in version 3
/// (`{3, {x, 0, id}, "name", synonym, "comment", 0, 0, id, 0}`) and choice parameter links as 5006.
fn release_825(tree: &mut B) {
    let B::L(list) = tree else { return };
    let name_block = list.len() == 8
        && tok(&list[0]) == "2"
        && matches!(&list[1], B::L(h) if h.len() == 3 && tok(&h[1]) == "0" && is_uuid(tok(&h[2])))
        && is_str(&list[2])
        && is_uuid(tok(&list[7]));
    if name_block {
        list[0] = B::from("3");
        list.push(B::from("0"));
    }
    if (tok(&list[0]) == "3" || tok(&list[0]) == "4") && list.len() > 7 && tok(&list[5]) == "1" && is_digits(tok(&list[6])) {
        order_states_825(list);
    }
    if list.len() >= 2 && tok(&list[0]) == "5004" && is_digits(tok(&list[1])) {
        list[0] = B::from("5006");
    }
    list.iter_mut().for_each(release_825);
}

fn register_descriptor(ctx: &mut Ctx, full: &str, el: &Element, path: &str, declared: Option<&str>, ids: &mut HashMap<String, String>) -> bool {
    let id = attr(el, "uuid").unwrap_or("");
    let key = id.to_lowercase();
    let descriptor_name = t(kid(Some(el), "Properties"), "Name");
    let invalid = if declared.map_or(false, |d| d != descriptor_name) {
        Some(format!("{path}: объявлено имя {}, в дескрипторе указано {}", declared.unwrap(), if descriptor_name.is_empty() { "(пусто)".into() } else { descriptor_name.clone() }))
    } else if ctx.ids.has(full) {
        Some(format!("{full}: повторное объявление в ChildObjects"))
    } else if !key.is_empty() && ids.contains_key(&key) {
        Some(format!("{path}: UUID {id} уже используется объектом {}", ids[&key]))
    } else {
        None
    };
    if let Some(m) = invalid {
        ctx.note(m);
        return false;
    }
    if !key.is_empty() {
        ids.insert(key, full.to_string());
    }
    true
}

/// The names of an object and its members, and its generated types (named).
fn named(ctx: &mut Ctx, full: &str, el: &Element, base: &str) {
    let id = attr(el, "uuid").unwrap_or("").to_string();
    std::sync::Arc::make_mut(&mut ctx.ids).set(full, &id);
    std::sync::Arc::make_mut(&mut ctx.names).insert(id.clone(), full.to_string());
    let props = kid(Some(el), "Properties");
    let ty = kid(props, "Type");
    let comps: Vec<&Element> = ty.map(|t| t.children.iter().filter(|c| matches!(c.local.as_str(), "Type" | "TypeSet" | "TypeId")).collect()).unwrap_or_default();
    if comps.len() == 1 {
        let single = comps[0];
        let txt = single.text.trim();
        if single.local == "Type" {
            let re = crate::re!(r"^cfg:(\w+)Ref\.(.+)$");
            if let Some(m) = re.captures(txt) {
                std::sync::Arc::make_mut(&mut ctx.ref_of).insert(full.to_string(), format!("{}.{}", &m[1], &m[2]));
            }
            let rs = crate::re!(r"^cfg:((?:Accounting|Accumulation|Calculation|Information)Register)RecordSet\.([^.]+)$");
            if rs.is_match(txt) {
                std::sync::Arc::make_mut(&mut ctx.record_set_types).insert(id.clone(), txt.to_string());
            }
        }
        if single.local == "TypeSet" {
            if let Some(d) = txt.strip_prefix("cfg:").filter(|d| d.starts_with("DefinedType.") && d.matches('.').count() == 1) {
                std::sync::Arc::make_mut(&mut ctx.ref_defined).insert(full.to_string(), d.to_string());
            }
        }
    }
    let owners = kids(kid(props, "Owners"), "Item");
    if owners.len() == 1 {
        std::sync::Arc::make_mut(&mut ctx.ref_of).insert(format!("{full}.Owner"), owners[0].text.trim().to_string());
    }
    for g in kids(kid(Some(el), "InternalInfo"), "GeneratedType") {
        let tid = t(Some(g), "TypeId");
        let n = attr(g, "name").unwrap_or("").to_string();
        std::sync::Arc::make_mut(&mut ctx.types).insert(tid.clone(), n.clone());
        std::sync::Arc::make_mut(&mut ctx.own_types).insert(format!("cfg:{n}"), tid);
    }
    let parts: Vec<&str> = full.split('.').collect();
    let mut kind = match parts.len() {
        2 => parts[0].to_string(),
        4 => format!("{}/{}", parts[0], parts[2]),
        _ => String::new(),
    };
    if parts[0] == "ExternalDataSource" && matches!(el.local.as_str(), "Table" | "Cube" | "DimensionTable") {
        kind = el.local.clone();
    }
    let owner = if kind == "DimensionTable" { format!("{}.{}", parts[1], parts.get(3).unwrap_or(&"")) } else { parts.get(1).unwrap_or(&"").to_string() };
    if !kind.is_empty() {
        if let Some(gen) = generated_types(ctx, &kind, el, Some(&owner), None) {
            for g in gen {
                std::sync::Arc::make_mut(&mut ctx.types).insert(g.ty.clone(), g.name.clone());
                std::sync::Arc::make_mut(&mut ctx.own_types).insert(format!("cfg:{}", g.name), g.ty);
            }
        }
    }
    let mut inline_ids: HashMap<String, String> = HashMap::new();
    for c in kid(Some(el), "ChildObjects").map(|c| c.children.iter().collect::<Vec<_>>()).unwrap_or_default() {
        if attr(c, "uuid").is_some() {
            let inline_name = format!("{full}.{}.{}", c.local, t(kid(Some(c), "Properties"), "Name"));
            register_descriptor(ctx, &inline_name, c, &format!("{base}.xml"), None, &mut inline_ids);
            named(ctx, &inline_name, c, base);
            continue;
        }
        let Some(dir) = r(&["memberDirs", &c.local]).as_str() else { continue };
        let name = c.text.trim();
        let member_base = format!("{base}/{dir}/{name}");
        let file = format!("{member_base}.xml");
        let Some(src) = ctx.file_str(&file) else { continue };
        let Some(member) = parse_el(&src, &c.local) else { continue };
        let member_name = format!("{full}.{}.{name}", c.local);
        let mut ids = HashMap::new();
        register_descriptor(ctx, &member_name, &member, &file, Some(name), &mut ids);
        named(ctx, &member_name, &member, &member_base);
    }
}

/// The text of an inline member's element in its owner's file (elementSrc).
fn element_src(src: &str, uuid: &str) -> String {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let mut lines: Vec<&str> = Vec::new();
    let mut seps: Vec<&str> = Vec::new();
    let mut rest = src;
    while let Some(i) = rest.find('\n') {
        let (l, sep) = if i > 0 && rest.as_bytes()[i - 1] == b'\r' { (&rest[..i - 1], &rest[i - 1..=i]) } else { (&rest[..i], &rest[i..=i]) };
        lines.push(l);
        seps.push(sep);
        rest = &rest[i + 1..];
    }
    lines.push(rest);
    seps.push("");
    let needle = format!("uuid=\"{uuid}\"");
    let Some(i) = lines.iter().position(|l| l.contains(&needle)) else { return String::new() };
    let re = crate::re!(r"^([ \t]*)<([^\s>]+)");
    let Some(m) = re.captures(lines[i]) else { return String::new() };
    let closing = format!("{}</{}>", &m[1], &m[2]);
    let end = (i..lines.len()).find(|j| lines[*j] == closing).unwrap_or(lines.len() - 1);
    let mut out = String::new();
    for j in i..=end {
        out.push_str(lines[j]);
        if j < end {
            out.push_str(seps[j]);
        }
    }
    out
}

/// The record of an object stream (objectStream).
fn object_stream(ctx: &mut Ctx, o: &Obj, el: &Element) -> Option<B> {
    ctx.cur_kind = o.kind.clone();
    ctx.cur_full = format!("{}.{}", o.kind, o.name);
    let where_ = format!("{}.{}", o.kind, o.name);
    let belong = belong_of(ctx, el);
    let tags = prop_tags(el, ctx, &o.kind, belong);
    let Some(tree) = skeleton(&ctx.fmt, &o.kind, Some(belong), Some(&tags), None, ctx.skeleton_release()) else {
        ctx.note(format!("{where_}: нет скелета вида {} с принадлежностью {belong}", o.kind));
        return None;
    };
    let Some(mut rec) = record_of(tree, None) else {
        ctx.note(format!("{where_}: в скелете нет блока имени"));
        return None;
    };
    let base = format!("{}/{}", dir_of(&o.kind).unwrap_or(""), o.name);
    write_head(ctx, &o.kind, &mut rec, el, &where_, Some(&base));
    if o.kind == "CommonCommand" {
        if let Some(B::L(link)) = get_at_mut(&mut rec.root, ".1.1.1") {
            if tok(&link[0]) == "2" && tok(&link[2]) == MEMBER_COMMAND_CLASS {
                link[1] = B::from(o.id.as_str());
            }
        }
    }
    write_internal(ctx, &o.kind, &mut rec, el, &o.src, None, &where_);
    write_props(ctx, &o.kind, &mut rec, el, &o.src, &where_);
    if o.kind == "CommonModule" && ctx.import_extension_xml && tok(&rec.nb()[5]) == "1" {
        let props_el = kid(Some(el), "Properties");
        if let Some(rk) = kind_rules(&ctx.fmt, "CommonModule", &rec.sig, "") {
            let unchecked: &[&str] = if ctx.fresh_extension_import { &["ClientManagedApplication", "Server", "ExternalConnection"] } else { &["ClientManagedApplication"] };
            for flag in unchecked {
                if let Some(p) = props(&rk).get(*flag).and_then(|r| sget(r, "path")) {
                    if kid(props_el, flag).is_none() {
                        set_at(&mut rec.root, p, B::from("0"));
                    }
                }
            }
            order_imported_common_module_states(ctx, &mut rec, &rk);
        }
    }
    if o.kind == "Task" && ctx.fresh_extension_import && tok(&rec.nb()[5]) == "1" && rec.sig == "33/52" {
        set_at(&mut rec.root, ".1.13", B::from(NIL));
        set_at(&mut rec.root, ".1.14", B::from(NIL));
    }
    if o.kind == "InformationRegister" && ctx.import_extension_xml && tok(&rec.nb()[5]) == "1" {
        normalize_imported_register(ctx, &mut rec, kid(Some(el), "Properties"));
    }
    if o.kind == "Role" && rec.sig == "6/5" && (!ctx.ext || ctx.fresh_extension_import && tok(&rec.nb()[5]) == "0") {
        set_at(&mut rec.root, ".1.2", B::from("1"));
    }
    let full = format!("{}.{}", o.kind, o.name);
    let mut tree = rec.root;
    write_members(ctx, &o.kind, &mut tree, el, &o.src, &o.name, &full, &base, &where_);
    write_modules(ctx, &o.kind, &o.id, &base);
    if o.kind == "CommonForm" {
        form_content(ctx, &o.id, &format!("{base}/Ext/"), &full, &where_, belong == "1");
    }
    if o.kind == "CommonTemplate" {
        let tt = t(kid(Some(el), "Properties"), "TemplateType");
        template_content(ctx, &o.id, &tt, &format!("{base}/"), &o.name, &where_);
    }
    if o.kind == "CommonPicture" {
        picture_stream(ctx, &o.id, &format!("{base}/Ext/"), &where_);
    }
    if o.kind == "ScheduledJob" {
        schedule_stream(ctx, &o.id, &base);
    }
    if o.kind == "WSReference" {
        ws_definition_stream(ctx, &o.id, &base);
    }
    let help_suffix = r(&["consts", "HELP_SUFFIX", &o.kind]).as_str().unwrap_or(".1").to_string();
    write_help(ctx, &format!("{}{help_suffix}", o.id), &format!("{base}/Ext/"));
    if o.kind == "Subsystem" {
        write_command_interface(ctx, &format!("{}.1", o.id), &format!("{base}/Ext/CommandInterface.xml"));
    }
    if o.kind == "Role" && ctx.has_file(&format!("{base}/Ext/Rights.xml")) {
        super::rights::rights_stream(ctx, &format!("{base}/Ext/Rights.xml"), &format!("{}.0", o.id), &where_, belong == "1");
    }
    if o.kind == "XDTOPackage" {
        if let Some(d) = ctx.files.get(&format!("{base}/Ext/Package.bin")) {
            ctx.streams.push((format!("{}.0", o.id), d.bytes()));
        }
    }
    if o.kind == "ExchangePlan" {
        if let Some(src) = ctx.file_str(&format!("{base}/Ext/Content.xml")) {
            match exchange_content(ctx, &src) {
                Some(v) => ctx.streams.push((format!("{}.1", o.id), stream_bytes(&brace::write(&v)))),
                None => ctx.note(format!("{where_}: Content.xml не собирается")),
            }
        }
    }
    if o.kind == "BusinessProcess" {
        if let Some(src) = ctx.file_str(&format!("{base}/Ext/Flowchart.xml")) {
            let mut notes = Vec::new();
            match super::flowchart::flowchart(ctx, &src, &mut notes) {
                Ok(v) => ctx.streams.push((format!("{}.7", o.id), stream_bytes(&brace::write(&v)))),
                Err(e) => ctx.note(format!("{where_}: Flowchart.xml не собирается ({e})")),
            }
            for n in notes {
                ctx.note(format!("{where_}: {n}"));
            }
        }
    }
    if let Some(src) = ctx.file_str(&format!("{base}/Ext/Predefined.xml")) {
        let suffix = match o.kind.as_str() {
            "Catalog" => Some(".1c"),
            "ChartOfCharacteristicTypes" => Some(".7"),
            _ => None,
        };
        let props_el = kid(Some(el), "Properties");
        match suffix.and_then(|sfx| super::predef::predefined(ctx, &o.kind, props_el, &src).map(|v| (sfx, v))) {
            Some((sfx, v)) => ctx.streams.push((format!("{}{sfx}", o.id), stream_bytes(&brace::write(&v)))),
            None => ctx.note(format!("{where_}: Predefined.xml не собирается")),
        }
    }
    if o.kind == "AccumulationRegister" {
        if let Some(src) = ctx.file_str(&format!("{base}/Ext/Aggregates.xml")) {
            match aggregates_stream(ctx, el, &src) {
                Ok(v) => ctx.streams.push((format!("{}.3", o.id), stream_bytes(&brace::write(&v)))),
                Err(e) => ctx.note(format!("{where_}: Aggregates.xml не собирается ({e})")),
            }
        }
    }
    if let Some(src) = ctx.file_str(&format!("{base}/Ext/AdditionalIndexes.xml")) {
        let suffix = match o.kind.as_str() {
            "Catalog" => Some(".1d"),
            "Document" | "InformationRegister" => Some(".3"),
            "AccumulationRegister" => Some(".4"),
            "DocumentJournal" => Some(".2"),
            _ => None,
        };
        match suffix.ok_or_else(|| anyhow!("у {} их нет", o.kind)).and_then(|sfx| additional_indexes_stream(&o.kind, &o.id, el, &src).map(|v| (sfx, v))) {
            Ok((sfx, v)) => ctx.streams.push((format!("{}{sfx}", o.id), stream_bytes(&brace::write(&v)))),
            Err(e) => ctx.note(format!("{where_}: AdditionalIndexes.xml не собирается ({e})")),
        }
    }
    Some(tree)
}

fn normalize_imported_register(ctx: &mut Ctx, rec: &mut Rec, props_el: Option<&Element>) {
    let Some(rk) = kind_rules(&ctx.fmt, "InformationRegister", &rec.sig, "") else { return };
    let rp = props(&rk);
    let period = rp.get("InformationRegisterPeriodicity");
    if let Some(period) = period.filter(|p| sget(p, "conv") == Some("map")) {
        if kid(props_el, "InformationRegisterPeriodicity").is_none() {
            if let Some(k) = map_key(period, "<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity>") {
                set_at(&mut rec.root, sget(period, "path").unwrap_or(""), key_value(&k));
            }
        }
    }
    if ctx.profile != "854" {
        return;
    }
    let write_state = rp.get("WriteMode").and_then(|r| r.get("presence")).and_then(|p| p.get("adopted")).and_then(|a| sget(a, "path")).and_then(|p| p.strip_prefix("@ps:"));
    let period_state = period.and_then(|r| r.get("presence")).and_then(|p| sget(p, "path")).and_then(|p| p.strip_prefix("@ps:"));
    let pairs = nb_pairs(rec.nb());
    if let (Some(w), Some(p)) = (write_state, period_state) {
        if pairs.iter().any(|x| tok(&x.0) == EXTENDED) {
            order_states(rec.nb_mut(), &pairs, &[Some(w.into()), Some(EXTENDED.into()), Some(p.into())]);
        }
    }
}

fn order_imported_common_module_states(ctx: &Ctx, rec: &mut Rec, rk: &Value) {
    let rp = props(rk);
    let pairs = nb_pairs(rec.nb());
    let present: Vec<String> = pairs.iter().map(|p| tok(&p.0).to_string()).collect();
    let names = pstate_names("CommonModule");
    let module_id = names.iter().find(|(_, n)| n == "Module").map(|(i, _)| i.clone());
    let state_id = |name: &str| -> Option<String> {
        if name == "Module" {
            module_id.clone()
        } else {
            rp.get(name).and_then(|r| r.get("presence")).and_then(|p| sget(p, "path")).map(|p| p.get(4..).unwrap_or("").to_string())
        }
    };
    let mut order: Vec<&str> = if ctx.profile == "854" {
        vec!["Synonym", "Global", "ExtendedConfigurationObject", "ClientManagedApplication", "Server", "ExternalConnection", "ClientOrdinaryApplication", "ServerCall", "ReturnValuesReuse", "Module"]
    } else {
        vec!["Synonym", "ReturnValuesReuse", "ExtendedConfigurationObject", "Global", "ClientManagedApplication", "Server", "ExternalConnection", "ClientOrdinaryApplication", "ServerCall", "Module"]
    };
    let has = |n: &str| state_id(n).map_or(false, |i| present.contains(&i));
    if ctx.profile == "854" && has("Synonym") {
        let i = order.iter().position(|x| *x == "ExternalConnection").unwrap();
        let v = order.remove(i);
        order.insert(0, v);
    }
    let complete = order[..order.len() - 1].iter().all(|n| has(n));
    if !complete && has("ServerCall") {
        if ctx.profile != "854" && !present.iter().any(|x| x == EXTENDED) {
            let i = order.iter().position(|x| *x == "ReturnValuesReuse").unwrap();
            order.remove(i);
            let j = order.iter().position(|x| *x == "ServerCall").unwrap();
            order.insert(j + 1, "ReturnValuesReuse");
        }
        let last = order.pop().unwrap();
        let j = order.iter().position(|x| *x == "ServerCall").unwrap();
        order.insert(j, last);
    }
    let ids: Vec<Option<String>> = order.iter().map(|n| state_id(n)).collect();
    order_states(rec.nb_mut(), &pairs, &ids);
}

/// The groups of a record by the tags of their classes: the first of each tag (groupsOf), as index paths.
fn groups_of(tree: &B, tags: &serde_json::Map<String, Value>) -> HashMap<String, Vec<usize>> {
    let mut out: HashMap<String, Vec<usize>> = HashMap::new();
    fn walk(v: &B, d: usize, path: &mut Vec<usize>, tags: &serde_json::Map<String, Value>, out: &mut HashMap<String, Vec<usize>>) {
        let Some(l) = v.list() else { return };
        if d > 6 {
            return;
        }
        for (i, y) in l.iter().enumerate() {
            path.push(i);
            if is_group(y) {
                if let Some(t) = tags.get(tok(&y.list().unwrap()[0])).and_then(Value::as_str) {
                    out.entry(t.to_string()).or_insert_with(|| path.clone());
                }
            } else {
                walk(y, d + 1, path, tags, out);
            }
            path.pop();
        }
    }
    walk(tree, 0, &mut Vec::new(), tags, &mut out);
    out
}

fn group_push(tree: &mut B, at: &[usize], item: B) {
    if let Some(g) = get_idx_mut(tree, at).and_then(|g| g.list_mut()) {
        g.push(item);
        g[1] = B::from(g.len() - 2);
    }
}

/// The members of a record: inline ones into its groups, forms and templates as streams of their own (writeMembers).
#[allow(clippy::too_many_arguments)]
fn write_members(ctx: &mut Ctx, kind: &str, tree: &mut B, el: &Element, src: &str, owner_name: &str, full: &str, base: &str, where_: &str) {
    let Some(co) = kid(Some(el), "ChildObjects") else { return };
    if co.children.is_empty() {
        return;
    }
    let tags = r(&["memberTags", kind]).as_object().cloned().unwrap_or_default();
    let groups = groups_of(tree, &tags);
    for c in &co.children {
        let tag = c.local.as_str();
        let Some(g) = groups.get(tag).cloned() else {
            ctx.note(format!("{where_}: нет группы членов {tag}"));
            continue;
        };
        let mwhere = format!("{where_}.{tag}.");
        if let Some(uuid) = attr(c, "uuid") {
            let mkind = format!("{}/{tag}", kind.split('/').next().unwrap_or(""));
            let msrc = element_src(src, uuid);
            let mname = t(kid(Some(c), "Properties"), "Name");
            let Some(mut item) = record_for(ctx, &mkind, c, &msrc, Some(owner_name), &format!("{mwhere}{mname}"), kind, None) else { continue };
            write_members(ctx, &format!("{kind}/{tag}"), &mut item, c, &msrc, &mname, &format!("{full}.{tag}.{mname}"), base, &format!("{mwhere}{mname}"));
            group_push(tree, &g, item);
            if tag == "Command" {
                write_module(ctx, &format!("{base}/Commands/{mname}/Ext/CommandModule.bsl"), &format!("{uuid}.2"));
            }
            continue;
        }
        let name = c.text.trim();
        let dir = r(&["memberDirs", tag]).as_str();
        let mbase = format!("{base}/{}/{name}", dir.unwrap_or(""));
        let fsrc = ctx.file_str(&format!("{mbase}.xml"));
        let (Some(_), Some(fsrc)) = (dir, fsrc) else {
            ctx.note(format!("{mwhere}{name}: нет файла {mbase}.xml"));
            continue;
        };
        let Some(fel) = parse_el(&fsrc, tag) else {
            ctx.note(format!("{mwhere}{name}: в файле нет {tag}"));
            continue;
        };
        let fid = attr(&fel, "uuid").unwrap_or("").to_string();
        ctx.member_ids.insert(format!("{full}.{tag}.{name}"), fid.clone());
        let Some(mut mt) = record_for(ctx, tag, &fel, &fsrc, Some(owner_name), &format!("{mwhere}{name}"), kind, Some(&mbase)) else { continue };
        let has_members = r(&["memberTags", tag]).is_object() && tag != "Form" && tag != "Template";
        if has_members {
            write_members(ctx, tag, &mut mt, &fel, &fsrc, name, &format!("{full}.{tag}.{name}"), &mbase, &format!("{mwhere}{name}"));
        }
        emit(ctx, &fid, &mt);
        group_push(tree, &g, B::from(fid.as_str()));
        if tag == "Form" {
            form_content(ctx, &fid, &format!("{mbase}/Ext/"), &format!("{full}.Form.{name}"), &format!("{mwhere}{name}"), belong_of(ctx, &fel) == "1");
            write_help(ctx, &format!("{fid}.1"), &format!("{mbase}/Ext/"));
        } else if tag == "Subsystem" {
            let hs = r(&["consts", "HELP_SUFFIX", "Subsystem"]).as_str().unwrap_or(".0").to_string();
            write_help(ctx, &format!("{fid}{hs}"), &format!("{mbase}/Ext/"));
            write_command_interface(ctx, &format!("{fid}.1"), &format!("{mbase}/Ext/CommandInterface.xml"));
        } else if tag == "Template" {
            let tt = t(kid(Some(&fel), "Properties"), "TemplateType");
            let owner = full.split('.').take(2).collect::<Vec<_>>().join(".");
            template_content(ctx, &fid, &tt, &format!("{mbase}/"), name, &owner);
        } else if !has_members {
            ctx.note(format!("{mwhere}{name}: член {tag} пока не собирается"));
        }
    }
}

const DIRECT_FORM_OWNERS: [&str; 8] = ["AccountingRegister", "BusinessProcess", "ChartOfAccounts", "ChartOfCharacteristicTypes", "Task", "Table", "Cube", "DimensionTable"];

/// An adopted member's skeleton as an own one: its descriptor `{v, {1,0,id}, name, synonym, comment, 1, n,
/// (state, value)×n, ...}` becomes `{3, {1,0,id}, name, synonym, comment, 0, 0, NIL, 0}`.
fn own_descriptor(mut tr: B) -> B {
    fn fix(b: &mut B) -> bool {
        let Some(l) = b.list_mut() else { return false };
        let is_head = l.len() >= 6
            && l[1].list().is_some_and(|x| x.len() == 3 && tok(&x[0]) == "1" && tok(&x[1]) == "0" && is_uuid(tok(&x[2])))
            && matches!(l[2], B::S(_));
        if is_head {
            let keep: Vec<B> = l[1..5].to_vec();
            let mut v = vec![B::from("3")];
            v.extend(keep);
            v.extend([B::from("0"), B::from("0"), B::from(crate::to_bin::values::NIL), B::from("0")]);
            *l = v;
            return true;
        }
        l.iter_mut().any(fix)
    }
    fix(&mut tr);
    tr
}

/// The skeleton of `Owner/Member` taken from another owner's member whose shape the rules of `kind` know:
/// a business process's command is built like a catalog's.
fn donor_skeleton(ctx: &Ctx, kind: &str, belong: &str, tags: &Tags, signature: Option<&str>) -> Option<B> {
    let (_, member) = kind.split_once('/')?;
    let fmt = ctx.fmt.as_str();
    let shapes: Vec<String> = r(&["kinds", fmt, kind]).as_object()?.keys().cloned().collect();
    let all = super::data::SK.get(fmt)?.as_object()?;
    for shape in &shapes {
        for (donor, list) in all {
            if donor == kind || donor.split_once('/').map(|(_, m)| m) != Some(member) {
                continue;
            }
            let Some(list) = list.as_object() else { continue };
            for b in [belong, if belong == "0" { "1" } else { "0" }] {
                if !list.contains_key(&format!("{b}|{shape}")) {
                    continue;
                }
                let tr = skeleton(fmt, donor, Some(b), Some(tags), Some(signature.unwrap_or(shape)), ctx.skeleton_release());
                if let Some(tr) = tr {
                    return Some(if b != belong && belong == "0" { own_descriptor(tr) } else { tr });
                }
            }
        }
    }
    None
}

/// One record of a member kind from its skeleton (recordFor).
#[allow(clippy::too_many_arguments)]
fn record_for(ctx: &mut Ctx, kind: &str, el: &Element, src: &str, owner: Option<&str>, where_: &str, owner_kind: &str, content_base: Option<&str>) -> Option<B> {
    let props_el = kid(Some(el), "Properties");
    let belong = belong_of(ctx, el);
    let ordinary = t(props_el, "FormType") == "Ordinary";
    let tree: B;
    let direct_form = kind == "Form" && DIRECT_FORM_OWNERS.contains(&owner_kind);
    if direct_form && ctx.ext && belong == "0" {
        ctx.note(format!("{where_}: форма объекта {owner_kind} пока не собирается"));
        return None;
    } else {
        let mut signature: Option<&str> = None;
        if kind == "Catalog/Attribute" && owner_kind == "Catalog" {
            // 8.3.25 writes a catalog's own attribute in the older record (5, without the last two cells)
            signature = Some(if ctx.skeleton_release() <= 25 { "5/6>27/23>2/3" } else { "6/8>27/23>2/3" });
        }
        if ctx.ext && kind == "Document/Attribute" && owner_kind == "Document" {
            signature = Some("6/7>27/23>2/3");
        }
        if ctx.fresh_extension_import && ctx.fmt == "83" && kind == "ChartOfCalculationTypes/Attribute" && owner_kind == "ChartOfCalculationTypes" {
            signature = Some("4/7>27/23>2/3");
        }
        if kind == "ChartOfCharacteristicTypes/Attribute" && owner_kind == "ChartOfCharacteristicTypes" && ctx.import_extension_xml && (ctx.fmt == "83" || ctx.profile == "854") && belong == "1" {
            signature = Some("3/8>27/23>2/3");
        }
        if kind == "InformationRegister/Resource" && ctx.import_extension_xml && ctx.profile == "854" {
            signature = Some("8/7>27/23>2/3");
        }
        if kind == "AccumulationRegister/Attribute" && t(props_el, "MarkNegatives") == "true" {
            signature = Some("4/6>27/23>2/3");
        }
        let tags = prop_tags(el, ctx, kind, belong);
        let found = skeleton(&ctx.fmt, kind, Some(belong), Some(&tags), signature, ctx.skeleton_release()).or_else(|| {
            // an own member of a kind seen only in extensions: the adopted skeleton with an own descriptor
            (belong == "0").then(|| skeleton(&ctx.fmt, kind, Some("1"), Some(&tags), signature, ctx.skeleton_release()).map(own_descriptor)).flatten()
        });
        // a member kind no sample had: the skeleton of another kind's member of the same shape
        let found = found.or_else(|| donor_skeleton(ctx, kind, belong, &tags, signature));
        let Some(mut tr) = found else {
            ctx.note(format!("{where_}: нет скелета вида {kind} с принадлежностью {belong}"));
            return None;
        };
        if kind == "Form" {
            // an ordinary form keeps the older descriptor {13, ...}
            if let Some(chain) = head_path(&tr, None) {
                let body_at = &chain[..chain.len() - 1];
                if let Some(ob) = get_idx_mut(&mut tr, body_at).and_then(|b| b.list_mut()) {
                    // so does a managed one of an 8.3 configuration in an older compatibility mode
                    let older = ctx.fmt == "83" && ctx.config_compatibility != 0 && ctx.config_compatibility < 80327 && !ctx.ext;
                    if tok(&ob[0]) == "14" && ob.len() == 6 && (ordinary || older) {
                        ob[0] = B::from("13");
                        ob.pop();
                    }
                }
            }
        }
        if direct_form && !ctx.ext {
            // these kinds keep their forms' descriptor without the {0, ...} wrapper of a catalog's
            if let Some(l) = tr.list_mut() {
                if let Some(inner) = l.get(1).and_then(|w| w.list()).filter(|w| w.len() == 2 && tok(&w[0]) == "0").map(|w| w[1].clone()) {
                    l[1] = inner;
                }
            }
        }
        tree = tr;
    }
    let Some(mut rec) = record_of(tree, None) else {
        ctx.note(format!("{where_}: в скелете нет блока имени"));
        return None;
    };
    write_head(ctx, kind, &mut rec, el, where_, content_base);
    let uuid = attr(el, "uuid").unwrap_or("").to_string();
    if kind.ends_with("/Command") && (ctx.fresh_extension_import || belong == "0") {
        if let Some(B::L(t0)) = rec.root.list_mut().and_then(|l| l.get_mut(0)) {
            if let Some(body) = t0.get_mut(1) {
                let body = if matches!(body, B::L(b) if tok(&b[0]) == "0") { body.list_mut().and_then(|b| b.get_mut(3)) } else { Some(body) };
                if let Some(B::L(b)) = body {
                    if let Some(B::L(link)) = b.get_mut(1) {
                        if tok(&link[0]) == "2" && tok(&link[2]) == MEMBER_COMMAND_CLASS {
                            link[1] = B::from(uuid.as_str());
                        }
                    }
                }
            }
        }
    }
    write_internal(ctx, kind, &mut rec, el, src, owner, where_);
    write_props(ctx, kind, &mut rec, el, src, where_);
    if ctx.fresh_metadata_import && kind == "Catalog/Attribute" && owner_kind == "Catalog" && belong == "0" && kid(props_el, "FillValue").is_none() {
        if let Some(p) = kind_rules(&ctx.fmt, kind, &rec.sig, "").and_then(|rk| props(&rk).get("FillValue").and_then(|r| sget(r, "path")).map(str::to_string)) {
            set_at(&mut rec.root, &p, B::L(vec![s("S"), s("")]));
        }
    }
    if ctx.fresh_extension_import && kind == "Catalog/Attribute" && owner_kind == "Catalog/TabularSection" && tok(&rec.nb()[5]) == "1" && rec.sig == "8/5>27/23>2/3" {
        if let Some(rk) = kind_rules(&ctx.fmt, kind, &rec.sig, "") {
            let rp = props(&rk);
            let path = |n: &str| rp.get(n).and_then(|r| sget(r, "path")).unwrap_or("").to_string();
            if kid(props_el, "ChoiceParameterLinks").is_none() {
                set_at(&mut rec.root, &path("ChoiceParameterLinks"), B::L(vec![B::from("5006"), B::from("0")]));
            }
            if kid(props_el, "DataHistory").is_none() {
                set_at(&mut rec.root, &path("DataHistory"), B::from("0"));
            }
            if kid(props_el, "Type").is_none() {
                let ty = xml::parse("<Type xmlns:v8=\"http://v8.1c.ru/8.1/data/core\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\"><v8:Type>xs:string</v8:Type><v8:StringQualifiers><v8:Length>10</v8:Length><v8:AllowedLength>Variable</v8:AllowedLength></v8:StringQualifiers></Type>").ok();
                let p = pattern(ty.as_ref(), &ctx.own_types, &mut |_| {});
                set_at(&mut rec.root, &path("Type"), p);
            }
            if ctx.profile != "854" {
                let nb = rec.nb_mut();
                let state_end = 7 + 2 * tok(&nb[6]).parse::<usize>().unwrap_or(0);
                if tok(&nb[0]) == "1" && nb.len() == state_end {
                    nb[0] = B::from("3");
                    nb.push(B::from(NIL));
                    nb.push(B::from("0"));
                } else if tok(&nb[0]) == "2" && nb.len() == state_end + 1 {
                    nb[0] = B::from("3");
                    nb.push(B::from("0"));
                }
            }
        }
    }
    Some(rec.root)
}

// ---------------------------------------------------------------- streams of an object

/// A module: a container of its info and its text, timestamps zero (moduleBytes).
fn module_bytes(text: &str) -> Vec<u8> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Container {
        block_size: 0x200,
        revision: 1,
        entries: vec![
            Entry { name: "info".into(), created: 0, modified: 0, data: stream_bytes("{3,1,0,\"\",0}") },
            Entry { name: "text".into(), created: 0, modified: 0, data: stream_bytes(text) },
        ],
    }
    .serialize()
}

fn write_module(ctx: &mut Ctx, path: &str, stream: &str) {
    if let Some(d) = ctx.files.get(path) {
        let b = module_bytes(&d.text());
        ctx.streams.push((stream.to_string(), b));
    } else if let Some(d) = ctx.files.get(&path.replace(".bsl", ".bin")) {
        ctx.streams.push((stream.to_string(), d.bytes()));
    }
}

fn write_modules(ctx: &mut Ctx, kind: &str, id: &str, base: &str) {
    let mods: Vec<(String, String)> = r(&["modules", kind])
        .as_array()
        .map(|a| a.iter().map(|m| (m.get(0).and_then(Value::as_str).unwrap_or("").to_string(), m.get(1).and_then(Value::as_str).unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    for (suffix, file) in mods {
        let path = format!("{}Ext/{file}", if base.is_empty() { String::new() } else { format!("{base}/") });
        write_module(ctx, &path, &format!("{id}{suffix}"));
    }
}

fn write_help(ctx: &mut Ctx, stream: &str, ext: &str) {
    if ctx.has_file(&format!("{ext}Help.xml")) {
        ctx.help_pending.push((stream.to_string(), ext.to_string()));
    }
}

/// The id a help link names: `Catalog.X/Help`, `Catalog.X.Form.Y/Help`.
const HELP_LINK_MEMBER: &str = "038b5c85-fb1c-4082-9c4c-e69f8928bf3a";

/// The help pages: links to metadata and pictures back to ids (the reverse of from_bin html_link_page).
fn write_pending_help(ctx: &mut Ctx) {
    let pending = std::mem::take(&mut ctx.help_pending);
    let id_of = |ctx: &Ctx, full: &str| ctx.ids.get(full).cloned().or_else(|| ctx.member_ids.get(full).cloned());
    for (stream, ext) in pending {
        let link = |v: &str| -> String {
            let Some(m) = crate::re!(r"^([A-Za-z]+\.[^/#]+)/(Help|Template)(#.*)?$").captures(v) else { return v.to_string() };
            match id_of(ctx, &m[1]) {
                Some(id) => format!("../id{id}/{HELP_LINK_MEMBER}{}", m.get(3).map_or("", |x| x.as_str())),
                None => v.to_string(),
            }
        };
        let picture = |v: &str| -> String {
            if let Some(name) = v.strip_prefix("StdPicture.") {
                return crate::to_bin::external::std_help_picture(name).unwrap_or_else(|| v.to_string());
            }
            if v.starts_with("CommonPicture.") {
                if let Some(id) = id_of(ctx, v) {
                    return format!("../../mdpicture/id{id}/00000000-0000-0000-0000-000000000000");
                }
            }
            v.to_string()
        };
        let mut notes = Vec::new();
        let r = crate::to_bin::external::help_stream_with(ctx.files, &ext, &mut notes, &|page| {
            crate::from_bin::cf::extra::rewrite_html_references(page, &link, &picture)
        });
        ctx.notes.extend(notes);
        match r {
            Ok(text) => ctx.streams.push((stream, stream_bytes(&text))),
            Err(e) => ctx.note(format!("{ext}Help.xml: {e}")),
        }
    }
}

/// An exchange plan's content: {2, n, (object, autorecord)×n, m, (object, 2)×m}.
/// The type of a reference to an aggregate of an accumulation register, as `<id>.3` names it.
const AGGREGATE_REF: &str = "ae135932-4f94-44df-92c1-c91f15a92848";

/// Aggregates.xml → `<id>.3`: a value table, columns: the aggregate, its use, its periodicity, a boolean per dimension
/// (in the order of the register's dimensions); a row per aggregate. Numbers as ibcmd 8.5.4 saves them.
pub(crate) fn aggregates_stream(_ctx: &Ctx, el: &Element, src: &str) -> Result<B> {
    aggregates_stream_of(el, src)
}

fn aggregates_stream_of(el: &Element, src: &str) -> Result<B> {
    let doc = xml::parse(src)?;
    let reg = t(kid(Some(el), "Properties"), "Name");
    // the register's dimensions: their ids and full names
    let dims: Vec<(String, String)> = kids(kid(Some(el), "ChildObjects"), "Dimension")
        .into_iter()
        .map(|d| (attr(d, "uuid").unwrap_or("").to_string(), format!("AccumulationRegister.{reg}.Dimension.{}", t(kid(Some(d), "Properties"), "Name"))))
        .collect();
    let k = 3 + dims.len();
    let pattern = |p: B| br![s("Pattern"), p];
    let mut cols = vec![B::from(k)];
    cols.push(br!["0", s(""), pattern(br![s("#"), AGGREGATE_REF]), s(""), "0"]);
    cols.push(br!["1", s(""), pattern(br![s("N")]), s(""), "0"]);
    cols.push(br!["2", s(""), pattern(br![s("N")]), s(""), "0"]);
    for (i, (id, _)) in dims.iter().enumerate() {
        let key = brace::write(&br![s("#"), AGGREGATE_REF, br!["1", id.as_str()]]);
        cols.push(br![B::from(3 + i), s(&key), pattern(br![s("B")]), s(""), "0"]);
    }
    let aggs: Vec<&Element> = doc.kids_named("Aggregate").collect();
    let mut rows = vec![B::from("1"), B::from(aggs.len())];
    for (n, a) in aggs.iter().enumerate() {
        let id = attr(a, "id").ok_or_else(|| anyhow!("агрегат без id"))?;
        let num = |v: String, names: fn(&str) -> Option<&'static str>, max: u32| -> Result<String> {
            (0..=max).map(|x| x.to_string()).find(|x| names(x) == Some(v.as_str())).ok_or_else(|| anyhow!("значение «{v}» не известно"))
        };
        let use_ = num(t(Some(a), "Use"), crate::from_bin::cf::extra::aggregate_use, 1)?;
        let per = num(t(Some(a), "Periodicity"), crate::from_bin::cf::extra::aggregate_periodicity, 6)?;
        let on: HashMap<String, bool> = kids(kid(Some(a), "Dimensions"), "Dimension").into_iter().map(|d| (attr(d, "ref").unwrap_or("").to_string(), t(Some(d), "") == "true")).collect();
        let mut row = vec![B::from("2"), B::from(n), B::from(k), br![s("#"), AGGREGATE_REF, br!["1", id]], br![s("N"), use_.as_str()], br![s("N"), per.as_str()]];
        for (_, name) in &dims {
            row.push(br![s("B"), if on.get(name).copied().unwrap_or(false) { "1" } else { "0" }]);
        }
        row.push(B::from("0"));
        rows.push(B::L(row));
    }
    let mut table = vec![B::from("2"), B::from(k)];
    for i in 0..k {
        table.push(B::from(i));
        table.push(B::from(i));
    }
    table.push(B::L(rows));
    table.push(B::from("-1"));
    table.push(B::from((aggs.len() as i64 - 1).to_string()));
    Ok(br!["0", br!["9", B::L(cols), B::L(table), br!["0", "0"]]])
}

/// The type of an additional index and of a field in it, as the stream names them.
const INDEX_REF: &str = "4b3b32e1-14f6-4ce8-b4c4-1bc85a74237e";
const INDEX_FIELD: &str = "07c5e7a4-56de-47f1-9895-724a499e8a8c";

/// AdditionalIndexes.xml → the object's stream (`.1d` catalog, `.3` document and information register,
/// `.4` accumulation register, `.2` journal): `{1, {n, index…}}`, as ibcmd 8.5.4 saves it.
pub(crate) fn additional_indexes_stream(kind: &str, own_id: &str, el: &Element, src: &str) -> Result<B> {
    let doc = xml::parse(src)?;
    let name = t(kid(Some(el), "Properties"), "Name");
    let full = format!("{kind}.{name}");
    // the members by name: attributes, dimensions, resources…; a tabular section's own, under its name
    let mut tables: HashMap<String, (String, HashMap<String, String>)> = HashMap::new();
    let members = |parent: Option<&Element>| -> HashMap<String, String> {
        let mut m = HashMap::new();
        for c in parent.map(|p| p.children.iter().collect::<Vec<_>>()).unwrap_or_default() {
            if matches!(c.local.as_str(), "Attribute" | "Dimension" | "Resource" | "AddressingAttribute" | "Column") {
                m.insert(t(kid(Some(c), "Properties"), "Name"), attr(c, "uuid").unwrap_or("").to_string());
            }
        }
        m
    };
    let kids_of = kid(Some(el), "ChildObjects");
    tables.insert(full.clone(), (own_id.to_string(), members(kids_of)));
    for ts in kids(kids_of, "TabularSection") {
        let tn = t(kid(Some(ts), "Properties"), "Name");
        tables.insert(format!("{full}.{tn}"), (attr(ts, "uuid").unwrap_or("").to_string(), members(kid(Some(ts), "ChildObjects"))));
    }
    let bag = if kind.ends_with("Register") { crate::from_bin::cf::conv::bag_codes(kind) } else { vec![] };
    let code_of = |f: &str| -> Option<String> {
        ["-2", "-3", "-4", "-5", "-100", "-101"]
            .into_iter()
            .find(|c| crate::from_bin::cf::extra::index_standard(kind, c) == Some(f))
            .map(String::from)
            .or_else(|| bag.iter().find(|(_, n)| n == f).map(|(c, _)| c.trim_matches(|x| x == '{' || x == '}').to_string()))
    };
    let mut list = vec![B::from(doc.kids_named("AdditionalIndex").count())];
    for ix in doc.kids_named("AdditionalIndex") {
        let id = attr(ix, "id").ok_or_else(|| anyhow!("индекс без id"))?;
        let table = t(Some(ix), "Table");
        let (tid, own) = tables.get(&table).ok_or_else(|| anyhow!("таблица «{table}» не найдена"))?;
        let fields = |tag: &str| -> Result<B> {
            let fs = kids(kid(Some(ix), tag), "Field");
            let mut v = vec![B::from(fs.len())];
            for f in fs {
                let n = t(Some(f), "");
                let inner = match own.get(&n) {
                    Some(fid) => br!["0", fid.as_str()],
                    None => br![code_of(&n).ok_or_else(|| anyhow!("поле «{n}» не найдено"))?],
                };
                v.push(br![s("#"), INDEX_FIELD, br!["1", inner]]);
            }
            Ok(B::L(v))
        };
        list.push(br![s("#"), INDEX_REF, br!["1", id, fields("IndexedFields")?, fields("AdditionalFields")?, s(&t(Some(ix), "Name")), br!["0", tid.as_str()], "1", "00000000-0000-0000-0000-000000000000"]]);
    }
    Ok(br!["1", B::L(list)])
}

fn exchange_content(ctx: &Ctx, src: &str) -> Option<B> {
    let doc = xml::parse(src).ok()?;
    let items: Vec<&Element> = doc.kids_named("Item").collect();
    let mut out = vec![B::from("2"), B::from(items.len())];
    for i in items {
        out.push(B::from(ctx.ids.get(&t(Some(i), "Metadata"))?.as_str()));
        out.push(B::from(if t(Some(i), "AutoRecord") == "Allow" { "1" } else { "0" }));
    }
    let changed: Vec<&Element> = kids(doc.kid("ExtensionProperty"), "Item");
    out.push(B::from(changed.len()));
    for i in changed {
        out.push(B::from(ctx.ids.get(&t(Some(i), "Metadata"))?.as_str()));
        out.push(B::from("2"));
    }
    Some(B::L(out))
}

/// A WS reference: `<id>.0` is a container of `0.wsdl` (Ext/WSDefinition.xml) and the schemas it imports.
fn ws_definition_stream(ctx: &mut Ctx, id: &str, base: &str) {
    let ext = format!("{base}/Ext/");
    let Some(wsdl) = ctx.file_str(&format!("{ext}WSDefinition.xml")) else { return };
    let wsdl = wsdl.strip_prefix('\u{feff}').unwrap_or(&wsdl).to_string();
    let mut entries = vec![Entry { name: "0.wsdl".into(), created: 0, modified: 0, data: wsdl.into_bytes() }];
    let mut more: Vec<(String, Vec<u8>)> = ctx
        .files
        .iter()
        .filter_map(|(k, d)| k.strip_prefix(&ext).filter(|n| !n.contains('/') && *n != "WSDefinition.xml").map(|n| (n.to_string(), d.bytes())))
        .collect();
    more.sort();
    entries.extend(more.into_iter().map(|(name, data)| Entry { name, created: 0, modified: 0, data }));
    let bytes = Container { block_size: 0x200, revision: 1, entries }.serialize();
    ctx.streams.push((format!("{id}.0"), bytes));
}

fn picture_stream(ctx: &mut Ctx, id: &str, ext: &str, where_: &str) {
    picture_file_stream(ctx, &format!("{id}.0"), ext, "Picture", where_);
}

/// `<ext><what>.xml` + `<ext><what>/<file>` (a common picture, the logo and splash of the configuration).
fn picture_file_stream(ctx: &mut Ctx, stream: &str, ext: &str, what: &str, where_: &str) {
    let Some(x) = ctx.file_str(&format!("{ext}{what}.xml")) else { return };
    let Ok(doc) = xml::parse(&x) else { return };
    let p = if doc.local == "Picture" { Some(&doc) } else { doc.kid("Picture") };
    let abs = t(p, "Abs");
    let data = if abs.is_empty() { None } else { ctx.files.get(&format!("{ext}{what}/{abs}")).map(|d| d.bytes()) };
    let Some(data) = data else {
        ctx.note(format!("{where_}: картинка {} не собирается", if abs.is_empty() { t(p, "Ref") } else { abs }));
        return;
    };
    let px = kid(p, "TransparentPixel");
    let text = picture_record(p, px, &data);
    ctx.streams.push((stream.to_string(), stream_bytes(&text)));
}

fn picture_record(picture: Option<&Element>, pixel: Option<&Element>, data: &[u8]) -> String {
    use base64::Engine;
    let flags = B::L(vec![
        B::from(if t(picture, "LoadTransparent") == "true" { "1" } else { "0" }),
        B::from("0"),
        B::from(pixel.and_then(|p| attr(p, "x")).unwrap_or("-1")),
        B::from(pixel.and_then(|p| attr(p, "y")).unwrap_or("-1")),
    ]);
    let b64 = base64::engine::general_purpose::STANDARD.encode(data);
    let mut enc = String::new();
    for (i, ch) in b64.as_bytes().chunks(64).enumerate() {
        if i > 0 {
            enc.push_str("\r\r\n");
        }
        enc.push_str(std::str::from_utf8(ch).unwrap());
    }
    format!("{{1,\r\n{},\r\n{{\r\n{{#base64:{enc}}}\r\n}}\r\n}}", brace::write_compact(&flags))
}

fn schedule_stream(ctx: &mut Ctx, id: &str, base: &str) {
    let Some(src) = ctx.file_str(&format!("{base}/Ext/Schedule.xml")) else { return };
    let doc = xml::parse(&src).ok();
    let schedule = doc.as_ref().filter(|d| d.local == "JobSchedule").and_then(|d| d.kid("Schedule"));
    fn record(el: &Element) -> Option<Vec<B>> {
        let a = |n: &str| attr(el, n).unwrap_or("").to_string();
        let dates = [a("BeginDate"), a("EndDate")];
        let times = [a("BeginTime"), a("EndTime"), a("CompletionTime")];
        let counters = [a("CompletionInterval"), a("RepeatPeriodInDay"), a("RepeatPause"), a("WeekDayInMonth"), a("DayInMonth"), a("WeeksPeriod"), a("DaysRepeatPeriod")];
        let date_re = crate::re!(r"^\d{4}-\d\d-\d\d$");
        let time_re = crate::re!(r"^\d\d:\d\d:\d\d$");
        let int_re = crate::re!(r"^-?\d+$");
        if !dates.iter().all(|v| date_re.is_match(v)) || !times.iter().all(|v| time_re.is_match(v)) || !counters.iter().all(|v| int_re.is_match(v)) {
            return None;
        }
        let week: Vec<String> = t(Some(el), "WeekDays").split_whitespace().map(str::to_string).collect();
        let months: Vec<String> = t(Some(el), "Months").split_whitespace().map(str::to_string).collect();
        if !week.iter().chain(months.iter()).all(|v| is_digits(v)) {
            return None;
        }
        let mut details = Vec::new();
        for d in kids(Some(el), "DetailedDailySchedules") {
            details.push(B::L(record(d)?));
        }
        let mut out: Vec<B> = dates.iter().map(|v| B::from(format!("{}000000", v.replace('-', "")))).collect();
        out.extend(times.iter().map(|v| B::from(format!("00010101{}", v.replace(':', "")))));
        out.extend(counters[..3].iter().map(B::from));
        out.push(B::from(week.len()));
        out.extend(week.iter().map(B::from));
        out.extend(counters[3..5].iter().map(B::from));
        out.push(B::from(months.len()));
        out.extend(months.iter().map(B::from));
        out.extend(counters[5..].iter().map(B::from));
        out.push(B::from(details.len()));
        out.extend(details);
        Some(out)
    }
    match schedule.and_then(record) {
        Some(d) => emit(ctx, &format!("{id}.0"), &B::L(d)),
        None => ctx.note(format!("{base}: не распознано расписание")),
    }
}

fn write_command_interface(ctx: &mut Ctx, stream: &str, path: &str) {
    super::ci::write_command_interface(ctx, stream, path);
}

fn template_content(ctx: &mut Ctx, id: &str, ty: &str, base: &str, name: &str, where_: &str) {
    if ty == "SpreadsheetDocument" {
        let Some(x) = ctx.file_str(&format!("{base}Ext/Template.xml")) else { return };
        let types: HashMap<String, String> = ctx.own_types.iter().map(|(k, v)| (k.rsplit(':').next().unwrap_or(k).to_string(), v.clone())).collect();
        let ids = &ctx.ids;
        let id_of = |n: &str| ids.get(n).cloned();
        let type_id = |n: &str| types.get(n).cloned();
        let opts = crate::to_bin::mxl::MxlBuildOpts {
            format: if ctx.fmt == "85" { "85".into() } else { "83".into() },
            compatibility: ctx.config_compatibility,
            version: String::new(),
            id_of: Some(&id_of),
            type_id: Some(&type_id),
        };
        match crate::to_bin::mxl::spreadsheet_stream(&x, &opts) {
            Ok(bytes) => ctx.streams.push((format!("{id}.0"), bytes)),
            Err(e) => ctx.note(format!("{where_}: макет {name}: {e}")),
        }
        return;
    }
    if matches!(ty, "GraphicalSchema" | "GeographicalSchema") {
        if ["Template.xml", "Template.bin", "Template.txt"].iter().any(|f| ctx.has_file(&format!("{base}Ext/{f}"))) {
            ctx.note(format!("{where_}: макет {name} ({ty}) пока не собирается"));
        }
        return;
    }
    let types: HashMap<String, String> = ctx.own_types.iter().map(|(k, v)| (k.rsplit(':').next().unwrap_or(k).to_string(), v.clone())).collect();
    let ids = &ctx.ids;
    let ext = ctx.ext;
    let style_id = |n: &str| ids.get(&format!("StyleItem.{n}")).cloned().or_else(|| if ext { base_style(n) } else { None });
    let picture_id = |n: &str| ids.get(&format!("CommonPicture.{n}")).cloned();
    let refs = crate::to_bin::dcs::DcsRefs { types: Some(&types), style_id: Some(&style_id), common_picture_id: Some(&picture_id), picture_file: None, v85: ctx.fmt == "85", xdto: ctx.skeleton_release() <= 25 };
    let mut notes = Vec::new();
    let out = crate::to_bin::external::template_stream(ty, ctx.files, base, name, &mut notes, Some(&refs));
    for n in notes {
        ctx.note(format!("{where_}: {n}"));
    }
    if let Some(bytes) = out {
        ctx.streams.push((format!("{id}.0"), bytes));
    }
}

fn form_content(ctx: &mut Ctx, id: &str, fdir: &str, full: &str, where_: &str, adopted: bool) {
    if let Some(b) = ctx.files.get(&format!("{fdir}Form.bin")) {
        ctx.streams.push((format!("{id}.0"), b.bytes()));
        return;
    }
    let Some(x) = ctx.file_str(&format!("{fdir}Form.xml")) else { return };
    let module = ctx.file_str(&format!("{fdir}Form/Module.bsl")).unwrap_or_default();
    let owner = full.split('.').take(2).collect::<Vec<_>>().join(".");
    let built = {
        let mut fo = crate::to_bin::form::ctx::Opts::default();
        fo.format = ctx.fmt.clone();
        fo.v854 = ctx.profile == "854";
        fo.release = ctx.release;
        fo.events_by_id = ctx.events_by_id;
        fo.compat = ctx.declared_compatibility as i64;
        fo.object_name = owner.clone();
        fo.module = module;
        {
            // `Enum.X.EnumValue.Y`, `Catalog.X.Predefined` → (the reference type, the value)
            design_refs(ctx);
            let refs = ctx.design_refs.clone().unwrap();
            fo.design_ref = Some(Box::new(move |v: &str| refs.get(v).cloned()));
        }
        fo.borrowed = adopted;
        // the names every form resolves against, made once (after the first pass they do not change)
        form_shared(ctx);
        let sh = ctx.form_shared.clone().unwrap();
        let s1 = sh.clone();
        fo.pattern = Some(Box::new(move |el: &Element, note: &mut dyn FnMut(String)| pattern(Some(el), &s1.own, note)));
        let s2 = sh.clone();
        fo.type_id = Some(Box::new(move |n: &str| s2.own.get(n).cloned()));
        let s3 = sh.clone();
        fo.picture_id = Some(Box::new(move |n: &str| s3.member.ids.get(&format!("CommonPicture.{n}")).cloned()));
        let s4 = sh.clone();
        let ext = ctx.ext;
        fo.style_id = Some(Box::new(move |n: &str| s4.member.ids.get(&format!("StyleItem.{n}")).cloned().or_else(|| if ext { base_style(n) } else { None })));
        let s5 = sh.clone();
        fo.palette_id = Some(Box::new(move |n: &str| s5.member.ids.get(&format!("PaletteColor.{n}")).cloned()));
        let s6 = sh.clone();
        fo.ref_id = Some(Box::new(move |n: &str| s6.member.ids.get(n).cloned()));
        // `InformationRegister.X.StandardCommand.OpenByValue.D` → {3 + the index of the master dimension D, X}
        let s7 = sh.clone();
        fo.interface_command = Some(Box::new(move |n: &str| {
            let (reg, dim) = n.split_once(".StandardCommand.OpenByValue.")?;
            let k = s7.masters.get(reg)?.iter().position(|d| d == dim)?;
            let id = s7.member.ids.get(reg)?;
            Some(B::L(vec![B::from((k + 3).to_string().as_str()), B::from(id.as_str())]))
        }));
        let files = ctx.files;
        let fd = fdir.to_string();
        fo.file = Some(Box::new(move |rel: &str| files.get(&format!("{fd}Form/{rel}")).map(|b| b.bytes())));
        let snapshot = sh.clone();
        let snap2 = sh.clone();
        let owner2 = owner.clone();
        fo.standard_code = Some(Box::new(move |n: &str, ty: Option<&str>| {
            if n == "Filter" && ty.is_some_and(|t| t.starts_with("cfg:InformationRegisterRecordSet.") || t.starts_with("cfg:AccountingRegisterRecordSet.")) {
                return Some("-60001".to_string());
            }
            let object = snap2.member.path_owner(ty, &owner2)?;
            let kind = object.split('.').next().unwrap_or("");
            super::rights::standard_attribute_code(kind, n).or_else(|| {
                // `Запись.Период`: EDT keeps a standard attribute by its Russian name, the platform takes it too
                // (an object's or a record's; a dynamic list's fields are its own)
                if ty.is_none_or(|t| t.contains("DynamicList")) {
                    return None;
                }
                let en = crate::from_edt::form_paths::std_names(kind).into_iter().find(|(r, _)| r == n)?.1;
                super::rights::standard_attribute_code(kind, &en)
            })
        }));
        fo.member_id = Some(Box::new(move |n: &str, parent: Option<&str>, chain: &[String], ty: Option<&str>| {
            let path: Vec<String> = if !chain.is_empty() { chain.to_vec() } else { parent.map(|p| vec![p.to_string()]).unwrap_or_default() };
            if ty == Some("cfg:ConstantsSet") && path.is_empty() {
                return snapshot.member.ids.get(&format!("Constant.{n}")).map(|id| B::L(vec![B::from("0"), B::from(id.as_str())]));
            }
            let object = snapshot.member.path_owner(ty, &owner)?;
            snapshot.member.member_of(&object, &path, n)
        }));
        let t0 = std::time::Instant::now();
        let b = crate::to_bin::form::build::build_form(&x, fo);
        FORM_NANOS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        b
    };
    for m in &built.notes {
        ctx.note(format!("{where_}: {m}"));
    }
    if let Some(text) = built.text {
        let body = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
        ctx.streams.push((format!("{id}.0"), stream_bytes(&body)));
    }
}

/// `Enum.X.EnumValue.Y`, `Catalog.X.Predefined` → (the reference type, the value): made once, from the first pass.
fn design_refs(ctx: &mut Ctx) {
    if ctx.design_refs.is_none() {
        let mut m = HashMap::new();
        for (full, id) in ctx.ids.map.iter().chain(ctx.predefined_ids.iter()) {
            let parts: Vec<&str> = full.split('.').collect();
            let fits = parts.len() == 4 && parts[2] == "EnumValue" || parts.len() == 3 && ctx.predefined_ids.contains_key(full.as_str());
            if !fits {
                continue;
            }
            if let Some(ty) = ctx.own_types.get(&format!("cfg:{}Ref.{}", parts[0], parts[1])) {
                m.insert(full.clone(), (ty.clone(), id.clone()));
            }
        }
        // `Enum.X.EmptyRef` → (the reference type, the empty id)
        for (name, ty) in ctx.own_types.iter() {
            if let Some(c) = crate::re!(r"^cfg:([A-Za-z]+)Ref\.(.+)$").captures(name) {
                m.insert(format!("{}.{}.EmptyRef", &c[1], &c[2]), (ty.clone(), "00000000-0000-0000-0000-000000000000".to_string()));
            }
        }
        ctx.design_refs = Some(std::sync::Arc::new(m));
    }
}

/// The names every form resolves against, made once (after the first pass they do not change).
fn form_shared(ctx: &mut Ctx) {
    if ctx.form_shared.is_none() {
        ctx.form_shared = Some(std::sync::Arc::new(FormShared {
            member: MemberIndex::from(ctx),
            own: (*ctx.own_types).clone(),
            masters: (*ctx.master_dimensions).clone(),
        }));
    }
}

/// What one object added to the context.
#[derive(Default)]
struct ObjectOut {
    streams: Vec<(String, Vec<u8>)>,
    notes: Vec<String>,
    help: Vec<(String, String)>,
    secs: f64,
}

/// The objects built on `threads` threads, each on its own copy of the context; their streams, notes and help
/// pages go back in the objects' order, as one thread would have left them.
fn objects_parallel(ctx: &mut Ctx, objects: &[Obj], threads: usize) -> Vec<(f64, String)> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let outs: Vec<std::sync::Mutex<ObjectOut>> = objects.iter().map(|_| Default::default()).collect();
    let base: &Ctx = ctx;
    // the weight of an object: the size of its files (its XML and its folder). A thread waits with an object while
    // those in work would weigh more than the budget (unless none is): large binary templates built on all cores
    // at once are what made the memory of a large configuration grow to 6 GB (ST-38b, as in cf2xml)
    let weights: Vec<usize> = {
        let mut of: HashMap<&str, usize> = HashMap::new();
        for (i, o) in objects.iter().enumerate() {
            of.insert(o.file.strip_suffix(".xml").unwrap_or(&o.file), i);
        }
        let mut w = vec![0usize; objects.len()];
        for (path, data) in ctx.files.iter() {
            let key = path.strip_suffix(".xml").unwrap_or(path);
            let folder = match key.match_indices('/').nth(1) {
                Some((k, _)) => &key[..k],
                None => key,
            };
            if let Some(&i) = of.get(folder) {
                w[i] += data.len();
            }
        }
        w
    };
    let budget = crate::common::heavy_budget_bytes();
    let load = (std::sync::Mutex::new(0usize), std::sync::Condvar::new());
    let member_ids: Vec<HashMap<String, String>> = std::thread::scope(|sc| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut c = base.clone();
                    c.streams.clear();
                    c.notes.clear();
                    c.help_pending.clear();
                    c.member_ids.clear();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(o) = objects.get(i) else { break };
                        let wt = weights[i].max(1);
                        {
                            let mut g = load.0.lock().unwrap();
                            while budget > 0 && *g > 0 && *g + wt > budget {
                                g = load.1.wait(g).unwrap();
                            }
                            *g += wt;
                        }
                        let to = std::time::Instant::now();
                        if let Some(el) = parse_el(&o.src, &o.kind) {
                            if let Some(tree) = object_stream(&mut c, o, &el) {
                                emit(&mut c, &o.id, &tree);
                            }
                        }
                        let packed = std::mem::take(&mut c.streams).into_iter().map(|(n, b)| (n, deflate(&b))).collect();
                        *outs[i].lock().unwrap() = ObjectOut {
                            streams: packed,
                            notes: std::mem::take(&mut c.notes),
                            help: std::mem::take(&mut c.help_pending),
                            secs: to.elapsed().as_secs_f64(),
                        };
                        *load.0.lock().unwrap() -= wt;
                        load.1.notify_all();
                    }
                    c.member_ids
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().expect("object thread")).collect()
    });
    for m in member_ids {
        ctx.member_ids.extend(m);
    }
    let mut slow = Vec::new();
    for (o, out) in objects.iter().zip(outs) {
        let out = out.into_inner().unwrap();
        ctx.packed.extend(out.streams);
        ctx.notes.extend(out.notes);
        ctx.help_pending.extend(out.help);
        slow.push((out.secs, format!("{}.{}", o.kind, o.name)));
    }
    slow
}

/// The time the forms took (EDTCONV_TRACE).
pub static FORM_NANOS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// What every form's builder looks names up in.
pub struct FormShared {
    member: MemberIndex,
    own: crate::to_bin::values::OwnTypes,
    masters: HashMap<String, Vec<String>>,
}

/// The names the form builder resolves members against (memberOf, pathOwner).
struct MemberIndex {
    ids: HashMap<String, String>,
    ref_of: HashMap<String, String>,
    ref_defined: HashMap<String, String>,
    types: HashMap<String, String>,
}
impl MemberIndex {
    fn from(ctx: &Ctx) -> Self {
        MemberIndex { ids: ctx.ids.map.clone(), ref_of: (*ctx.ref_of).clone(), ref_defined: (*ctx.ref_defined).clone(), types: (*ctx.types).clone() }
    }
    fn reference_target(&self, full: &str) -> Option<String> {
        if let Some(r) = self.ref_of.get(full) {
            return Some(r.clone());
        }
        let mut cur = full.to_string();
        let mut seen = std::collections::HashSet::new();
        while let Some(next) = self.ref_defined.get(&cur) {
            if !seen.insert(cur.clone()) {
                break;
            }
            cur = next.clone();
            if let Some(r) = self.ref_of.get(&cur) {
                return Some(r.clone());
            }
        }
        None
    }
    fn path_owner(&self, ty: Option<&str>, owner: &str) -> Option<String> {
        let mut ty = ty.unwrap_or("").to_string();
        if is_uuid(&ty) {
            if let Some(n) = self.types.get(&ty) {
                ty = format!("cfg:{n}");
            }
        }
        if let Some(d) = ty.strip_prefix("cfg:").filter(|d| d.starts_with("DefinedType.")) {
            return self.reference_target(d);
        }
        let re = crate::re!(r"^cfg:(\w+?)(?:Object|Ref|RecordSet|RecordManager)\.(.+)$");
        if let Some(m) = re.captures(&ty) {
            if dir_of(&m[1]).is_some() {
                return Some(format!("{}.{}", &m[1], &m[2]));
            }
        }
        Some(owner.to_string())
    }
    fn at(&self, o: &str, m: &str) -> Option<String> {
        ["Attribute", "Dimension", "Resource", "AddressingAttribute", "AccountingFlag", "Field"].iter().map(|k| format!("{o}.{k}.{m}")).find(|k| self.ids.contains_key(k))
    }
    fn bag_code(kind: &str, n: &str) -> Option<B> {
        let cs = r(&["bag", "codes", kind]).as_object()?;
        let k = cs.iter().find(|(_, v)| v.as_str() == Some(n))?.0;
        Some(B::L(vec![B::from(&k[1..k.len() - 1])]))
    }
    fn member_of(&self, obj: &str, chain: &[String], n: &str) -> Option<B> {
        let mut cur = obj.to_string();
        for (i, step) in chain.iter().enumerate() {
            let ts = format!("{cur}.TabularSection.{step}");
            if self.ids.contains_key(&ts) {
                cur = ts;
                continue;
            }
            // `X.Ref` is the object X (of a tabular section row: its owner)
            if step == "Ref" || step == "Ссылка" {
                cur = cur.split(".TabularSection.").next().unwrap_or(&cur).to_string();
                continue;
            }
            if step == "Owner" {
                if let Some(o) = self.ref_of.get(&format!("{cur}.Owner")) {
                    cur = o.clone();
                    continue;
                }
            }
            let Some(a) = self.at(&cur, step) else { return None };
            match self.reference_target(&a) {
                Some(r) => cur = r,
                None => return if i == chain.len() - 1 { None } else { None },
            }
        }
        let id = self.at(&cur, n).and_then(|k| self.ids.get(&k).cloned()).or_else(|| self.ids.get(&format!("{cur}.TabularSection.{n}")).cloned());
        if let Some(id) = id {
            return Some(B::L(vec![B::from("0"), B::from(id)]));
        }
        if !cur.contains(".TabularSection.") {
            if let Some(id) = self.ids.get(&format!("CommonAttribute.{n}")) {
                return Some(B::L(vec![B::from("0"), B::from(id.as_str())]));
            }
        }
        if chain.is_empty() || cur.contains(".TabularSection.") {
            return None;
        }
        Self::bag_code(cur.split('.').next().unwrap_or(""), n)
    }
}

// ---------------------------------------------------------------- the root

fn configuration_section_index(tree: &B) -> Option<usize> {
    tree.list()?.iter().position(|v| matches!(v, B::L(l) if l.first().map(tok) == Some(CONFIG_PROPS)))
}

fn root_stream(ctx: &mut Ctx, cfg_el: &Element, src: &str, objects: &[Obj]) -> Option<B> {
    let kind = if ctx.ext { "Configuration:cfe" } else { "Configuration:cf" };
    let tags = prop_tags(cfg_el, ctx, "Configuration", "0");
    let mut tree = skeleton(&ctx.fmt.clone(), kind, None, Some(&tags), None, ctx.skeleton_release())?;
    let uuid = attr(cfg_el, "uuid").unwrap_or("").to_string();
    tree.list_mut()?[1] = B::L(vec![B::from(uuid.as_str())]);
    let sec_i = configuration_section_index(&tree)?;
    // the record of the properties section
    let sec_id = {
        let sec = &tree.list()?[sec_i];
        let hp = head_path(sec, None)?;
        let nb = get_idx(sec, &hp)?.list()?;
        tok(&nb[1].list()?[2]).to_string()
    };
    let mut rec = record_of(tree, Some(&sec_id.to_lowercase()))?;
    let mut fake = cfg_el.clone();
    fake.attrs.retain(|a| a.name != "uuid");
    fake.attrs.push(xml::Attr { name: "uuid".into(), local: "uuid".into(), ns: String::new(), value: sec_id.clone() });
    write_head(ctx, "Configuration", &mut rec, &fake, "Configuration", Some(""));
    write_internal(ctx, "Configuration", &mut rec, cfg_el, src, None, "Configuration");
    write_props(ctx, "Configuration", &mut rec, cfg_el, src, "Configuration");
    let props_el = kid(Some(cfg_el), "Properties");
    let mut tree = rec.root;
    // the body of the properties: {.., {.., {version, ...}}}
    if ctx.ext {
        if let Some(body) = tree.list_mut().and_then(|l| l.get_mut(sec_i)).and_then(|s| s.list_mut()).and_then(|s| s.get_mut(1)).and_then(|s| s.list_mut()).and_then(|s| s.get_mut(1)).and_then(|b| b.list_mut()) {
            if ctx.profile == "854" && tok(&body[0]) == "76" && body.len() == 77 {
                extension_policy_854(body, props_el);
            }
            let b43 = tok(&body[43]).to_string();
            if tok(&body[0]) == "68" && body.len() == 61 && kid(props_el, "CompatibilityMode").is_none() && b43.len() == 5 && b43.starts_with('8') && is_digits(&b43) {
                // This layout can store the declared extension mode in both cells.
                body[26] = B::from(b43.as_str());
            }
            if (tok(&body[0]) == "76" && body.len() == 77) || (ctx.profile == "854" && tok(&body[0]) == "79" && body.len() == 81) {
                let b43 = tok(&body[43]).to_string();
                if b43.len() == 5 && b43.starts_with('8') && is_digits(&b43) {
                    body[26] = B::from(b43);
                }
                let roles = kids(kid(props_el, "DefaultRoles"), "Item");
                if roles.len() == 1 {
                    if let Some(rid) = ctx.ids.get(roles[0].text.trim()) {
                        if objects.iter().any(|o| o.kind == "Role" && &o.id == rid) {
                            body[12] = B::from(rid.as_str());
                        }
                    }
                }
            }
        }
    }
    if ctx.ext && ctx.profile == "854" {
        add_queue_class(&mut tree, sec_i);
    }
    // the objects by their classes' groups
    let mut by_kind: Vec<(String, Vec<String>)> = Vec::new();
    for o in objects {
        match by_kind.iter_mut().find(|(k, _)| *k == o.kind) {
            Some((_, v)) => v.push(o.id.clone()),
            None => by_kind.push((o.kind.clone(), vec![o.id.clone()])),
        }
    }
    let classes = r(&["classes"]).as_object().cloned().unwrap_or_default();
    let mut placed: Vec<String> = Vec::new();
    fn walk(v: &mut B, d: usize, classes: &serde_json::Map<String, Value>, by_kind: &[(String, Vec<String>)], placed: &mut Vec<String>) {
        if d > 6 {
            return;
        }
        let Some(l) = v.list_mut() else { return };
        for g in l.iter_mut() {
            let class = if is_group(g) { classes.get(tok(&g.list().unwrap()[0])).and_then(Value::as_str).map(str::to_string) } else { None };
            if let Some(k) = class {
                let ids = by_kind.iter().find(|(kk, _)| *kk == k).map(|(_, v)| v.clone()).unwrap_or_default();
                let head = g.list().unwrap()[0].clone();
                let mut nv = vec![head, B::from(ids.len())];
                nv.extend(ids.iter().map(|i| B::from(i.as_str())));
                *g = B::L(nv);
                placed.push(k);
            } else {
                walk(g, d + 1, classes, by_kind, placed);
            }
        }
    }
    let n = tree.list().map(|l| l.len()).unwrap_or(0);
    for s in 3..n {
        let item = &mut tree.list_mut().unwrap()[s];
        walk(item, 0, &classes, &by_kind, &mut placed);
    }
    for (k, _) in &by_kind {
        if !placed.contains(k) {
            ctx.note(format!("Configuration: нет группы для вида {k}"));
        }
    }
    if ctx.fresh_extension_import {
        // Native imports assign different numbers to this empty trailer. Zero is accepted on load.
        if let Some(tail) = tree.list_mut().and_then(|l| l.last_mut()).and_then(|t| t.list_mut()) {
            if tail.len() == 2 {
                let ok0 = matches!(&tail[0], B::L(x) if x.len() == 3 && tok(&x[0]) == "1" && str_of(&x[1]) == Some("") && str_of(&x[2]) == Some(""));
                if ok0 {
                    if let Some(t1) = tail[1].list_mut() {
                        if t1.len() == 1 {
                            t1[0] = B::from("0");
                        }
                    }
                }
            }
        }
    }
    if ctx.ext && ctx.skeleton_release() <= 25 {
        root_825(ctx, &mut tree, sec_i, props_el, objects);
    }
    Some(tree)
}

/// 8.5.4 lists the class of queues among the extension's classes (empty when it has none), before the XDTO packages.
fn add_queue_class(tree: &mut B, sec_i: usize) {
    const QUEUE: &str = "c2d63c52-1e2e-45af-bb2d-490d6cf869bf";
    const XDTO_PACKAGE: &str = "cc9df798-7c94-4616-97d2-7aa0b7bc515e";
    let Some(section) = tree.list_mut().and_then(|l| l.get_mut(sec_i)).and_then(|s| s.list_mut()).and_then(|s| s.get_mut(1)).and_then(|s| s.list_mut()) else { return };
    if section.len() <= 3 || !is_digits(tok(&section[2])) {
        return;
    }
    let class = |e: &B, id: &str| matches!(e, B::L(x) if x.first().map(tok) == Some(id));
    if section.iter().any(|e| class(e, QUEUE)) {
        return;
    }
    let Some(at) = section.iter().position(|e| class(e, XDTO_PACKAGE)) else { return };
    section.insert(at, B::L(vec![B::from(QUEUE), B::from("0")]));
    let count: usize = tok(&section[2]).parse().unwrap_or(0);
    section[2] = B::from(count + 1);
}

/// The extension's root record of 8.5.4 (79) is the one of 8.5 (76) with four more cells:
/// 77 the default check of the extended properties, 78 the actions when extended objects are missing
/// ({N, uuid} rows from 103 = ExtendedObject down to 100 = AdoptedObject), 79 the type reduction mode, 80 always 1.
/// The codes are the ones the platform 8.5.4 saves (Error 0, Warning 1, Ignore 2, Auto 3;
/// TransformValues 0, DeleteData 1, Deny 2).
pub fn extension_policy_854(body: &mut Vec<B>, props: Option<&Element>) {
    const ACTION_TYPE: &str = "6a4b6382-60b7-4dee-8a24-9c72c8bf7b98";
    let code = |v: &str, names: &[&str], default: usize| names.iter().position(|n| *n == v.trim()).unwrap_or(default);
    let check = kid(props, "DefaultExtensionPropertyCheckAction").map_or(0, |e| code(&e.text, &EXTENSION_ACTIONS, 0));
    let missing = kid(props, "ActionOnExtendedConfigurationObjectsMissing");
    let mut rows = vec![B::from("4")];
    for (n, name) in [(103, "ExtendedObject"), (102, "CheckedObject"), (101, "NotifiedObject"), (100, "AdoptedObject")] {
        let v = missing.and_then(|m| m.children.iter().find(|c| c.name.rsplit(':').next() == Some(name))).map_or(0, |e| code(&e.text, &EXTENSION_ACTIONS, 0));
        rows.push(B::L(vec![
            B::L(vec![s("N"), B::from(n.to_string().as_str())]),
            B::L(vec![s("#"), B::from(ACTION_TYPE), B::L(vec![B::from(ACTION_TYPE), B::from(v)])]),
        ]));
    }
    let reduction = kid(props, "TypeReductionByConfigurationExtensionMode").map_or(0, |e| code(&e.text, &["TransformValues", "DeleteData", "Deny"], 0));
    body[0] = B::from("79");
    body.push(B::from(check));
    body.push(B::L(rows));
    body.push(B::from(reduction));
    body.push(B::from("1"));
}

/// The extension root as ibcmd 8.3.25 imports it: the record 67 (one cell less, the default role
/// also in cell 12), the class list without the class 8.3.25 lacks, the shorter trailer, and the
/// command interfaces marked extended once the extension adds a subsystem of its own.
fn root_825(ctx: &Ctx, tree: &mut B, sec_i: usize, props_el: Option<&Element>, objects: &[Obj]) {
    const NEWER_CLASS: &str = "a7641777-7813-45c6-96ef-9d51587a6ac6";
    const COMMAND_INTERFACES: [&str; 2] = ["9dfcabbf-6a7a-48aa-8721-df5e78b367c6", "7f676314-716a-4d54-8335-a71a3857b21c"];
    let own_subsystem = objects.iter().any(|o| o.kind == "Subsystem" && !o.src.contains("<ObjectBelonging>Adopted</ObjectBelonging>"));
    let Some(list) = tree.list_mut() else { return };
    if let Some(section) = list.get_mut(sec_i).and_then(|s| s.list_mut()).and_then(|s| s.get_mut(1)).and_then(|s| s.list_mut()) {
        if let Some(body) = section.get_mut(1).and_then(|b| b.list_mut()) {
            if tok(&body[0]) == "68" && body.len() == 61 {
                body[0] = B::from("67");
                body.pop();
                let roles = kids(kid(props_el, "DefaultRoles"), "Item");
                if roles.len() == 1 {
                    if let Some(rid) = ctx.ids.get(roles[0].text.trim()) {
                        if objects.iter().any(|o| o.kind == "Role" && &o.id == rid) {
                            body[12] = B::from(rid.as_str());
                        }
                    }
                }
            }
            if own_subsystem {
                if let Some(nb) = body.get_mut(1).and_then(|n| n.list_mut()).and_then(|n| n.get_mut(1)).and_then(|n| n.list_mut()) {
                    if nb.len() > 7 && tok(&nb[5]) == "1" && is_digits(tok(&nb[6])) {
                        let mut n: usize = tok(&nb[6]).parse().unwrap_or(0);
                        for id in COMMAND_INTERFACES {
                            let at = 7 + 2 * n;
                            if at <= nb.len() && !(0..n).any(|k| tok(&nb[7 + 2 * k]) == id) {
                                nb.insert(at, B::from("3"));
                                nb.insert(at, B::from(id));
                                n += 1;
                            }
                        }
                        nb[6] = B::from(n);
                    }
                }
            }
        }
        // the classes: {id, n, ...} listed after the count in cell 2
        if section.len() > 3 && is_digits(tok(&section[2])) {
            let before = section.len();
            section.retain(|e| !matches!(e, B::L(x) if x.first().map(tok) == Some(NEWER_CLASS)));
            if section.len() < before {
                let count: usize = tok(&section[2]).parse().unwrap_or(0);
                section[2] = B::from(count.saturating_sub(before - section.len()));
            }
        }
    }
    if let Some(tail) = list.last_mut().and_then(|t| t.list_mut()) {
        let trailer = tail.len() == 2
            && matches!(&tail[0], B::L(x) if x.len() == 3 && tok(&x[0]) == "1" && str_of(&x[1]) == Some("") && str_of(&x[2]) == Some(""))
            && matches!(&tail[1], B::L(x) if x.len() == 1);
        if trailer {
            tail.pop();
            if let Some(x) = tail[0].list_mut() {
                x[0] = B::from("0");
            }
        }
    }
}

// ---------------------------------------------------------------- the container

fn sha1_b64(data: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(sha1(data))
}

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

/// The streams compressed on all cores, in their order; each raw stream is freed once it is compressed (ST-38b).
fn deflate_streams(streams: Vec<(String, Vec<u8>)>) -> Vec<Entry> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let (names, raw): (Vec<String>, Vec<Vec<u8>>) = streams.into_iter().unzip();
    let slots: Vec<std::sync::Mutex<Vec<u8>>> = raw.into_iter().map(std::sync::Mutex::new).collect();
    let threads = crate::common::threads(16);
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(slot) = slots.get(i) else { break };
                let raw = std::mem::take(&mut *slot.lock().unwrap());
                let packed = deflate(&raw);
                drop(raw);
                *slot.lock().unwrap() = packed;
            });
        }
    });
    names.into_iter().zip(slots).map(|(name, d)| Entry { name, created: 0, modified: 0, data: d.into_inner().unwrap() }).collect()
}

/// A configuration file (.cf): the object streams, `root` (the configuration object), `version` (the format)
/// and `versions` (an id of every stream, for the comparison of configurations; new ones each build).
pub fn pack_cf(streams: Vec<(String, Vec<u8>)>, root_id: &str, version: &str) -> Vec<u8> {
    pack_cf_with(streams, Vec::new(), root_id, version).serialize()
}

/// [`pack_cf`] with some streams already deflated (`packed`), as a container to write.
fn pack_cf_with(streams: Vec<(String, Vec<u8>)>, packed: Vec<(String, Vec<u8>)>, root_id: &str, version: &str) -> Container {
    let v = if version.is_empty() { "80316" } else { version };
    let mut out: Vec<Entry> = deflate_streams(streams);
    out.extend(packed.into_iter().map(|(name, data)| Entry { name, created: 0, modified: 0, data }));
    let fixed = [
        ("root", format!("{{2,{root_id},}}")),
        ("version", format!("{{\r\n{{216,0,\r\n{{{v},0}}\r\n}}\r\n}}")),
    ];
    for (n, t) in &fixed {
        out.push(Entry { name: n.to_string(), created: 0, modified: 0, data: deflate(&stream_bytes(t)) });
    }
    let mut names: Vec<String> = out.iter().map(|e| e.name.clone()).collect();
    names.push("versions".into());
    let mut list = format!("{{1,{},\"\",{}", names.len() + 1, uuid::Uuid::new_v4());
    for n in &names {
        list.push_str(&format!(",\"{n}\",{}", uuid::Uuid::new_v4()));
    }
    list.push('}');
    out.push(Entry { name: "versions".into(), created: 0, modified: 0, data: deflate(&stream_bytes(&list)) });
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Container { block_size: 0x200, revision: 8, entries: out }
}

fn pack(ctx: &mut Ctx, root_id: &str) -> Result<(Container, Vec<String>)> {
    let mut streams = std::mem::take(&mut ctx.streams);
    streams.sort_by(|a, b| a.0.cmp(&b.0));
    let packed = std::mem::take(&mut ctx.packed);
    if !ctx.ext {
        return Ok((pack_cf_with(streams, packed, root_id, &ctx.version), std::mem::take(&mut ctx.notes)));
    }
    let mut out: Vec<Entry> = deflate_streams(streams);
    out.extend(packed.into_iter().map(|(name, data)| Entry { name, created: 0, modified: 0, data }));
    let root_pointer = format!("{{2,{root_id},}}");
    let ver = if ctx.profile == "854" && ctx.version.parse::<u32>().unwrap_or(0) >= 80504 {
        B::L(vec![B::from("217"), B::from("0"), B::L(vec![B::from("80504"), B::from("1"), B::L(vec![B::from("3b294bed-fed0-4338-ba85-4a9e4d03f4ed")])])])
    } else {
        let v = if ctx.version.is_empty() { "80327".to_string() } else { ctx.version.clone() };
        B::L(vec![B::from("216"), B::from("0"), B::L(vec![B::from(v), B::from("0")])])
    };
    let mut list = vec![B::from(out.len())];
    for e in &out {
        list.push(s(e.name.clone()));
        list.push(B::from(sha1_b64(&e.data)));
    }
    let configinfo = format!("{},\r\n{root_pointer},\r\n{}", brace::write(&B::L(vec![B::from("0"), ver])), brace::write(&B::L(list)));
    out.push(Entry { name: "configinfo".into(), created: 0, modified: 0, data: deflate(&stream_bytes(&configinfo)) });
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((Container { block_size: 0x200, revision: 8, entries: out }, std::mem::take(&mut ctx.notes)))
}

#[cfg(test)]
mod ext_stream_tests {
    use super::*;

    fn norm(b: &B) -> String {
        brace::write(b).replace("\r\n", "\n")
    }

    /// ED-8b: the stream of Aggregates.xml is byte for byte what ibcmd 8.5.4 saves (the demo configuration).
    #[test]
    fn aggregates_stream_as_ibcmd_saves_it() {
        let el = xml::parse(r#"<AccumulationRegister uuid="2385e9b7-636d-421a-a491-100c7e78752e"><Properties><Name>Продажи</Name></Properties><ChildObjects><Resource uuid="5cfd157d-a3c0-4c43-a737-3404c1015e13"><Properties><Name>Сумма</Name></Properties></Resource><Dimension uuid="4b27c3c7-b8d1-42c8-9b69-b0a14ee343b9"><Properties><Name>Покупатель</Name></Properties></Dimension><Dimension uuid="2994e175-6c8a-41aa-9095-96a080fbf3af"><Properties><Name>Товар</Name></Properties></Dimension></ChildObjects></AccumulationRegister>"#).unwrap();
        let src = r#"<AccumulationRegisterAggregates xmlns="http://v8.1c.ru/8.3/xcf/extrnprops">
	<Aggregate id="b309b8a5-8fe5-4cc4-b1b6-4db218dbdb56"><Use>Auto</Use><Periodicity>Auto</Periodicity><Dimensions>
		<Dimension ref="AccumulationRegister.Продажи.Dimension.Покупатель">true</Dimension>
		<Dimension ref="AccumulationRegister.Продажи.Dimension.Товар">false</Dimension></Dimensions></Aggregate>
	<Aggregate id="db2da9ec-4c6c-4ce4-be7a-cf1da89003c2"><Use>Auto</Use><Periodicity>Auto</Periodicity><Dimensions>
		<Dimension ref="AccumulationRegister.Продажи.Dimension.Покупатель">false</Dimension>
		<Dimension ref="AccumulationRegister.Продажи.Dimension.Товар">true</Dimension></Dimensions></Aggregate>
</AccumulationRegisterAggregates>"#;
        let v = aggregates_stream_of(&el, src).unwrap();
        assert_eq!(norm(&v), AGG_IBCMD.trim_end());
    }

    /// ED-8b: the stream of AdditionalIndexes.xml of a catalog is what ibcmd 8.5.4 saves.
    #[test]
    fn additional_indexes_stream_as_ibcmd_saves_it() {
        let el = xml::parse(r#"<Catalog uuid="5a77ed34-389a-45e7-85f4-1a2a7b95fd80"><Properties><Name>Товары</Name></Properties><ChildObjects><Attribute uuid="6a2dc040-b77f-467a-86c7-735fb825f1da"><Properties><Name>Артикул</Name></Properties></Attribute></ChildObjects></Catalog>"#).unwrap();
        let src = r#"<AdditionalIndexes xmlns="http://v8.1c.ru/8.3/xcf/extrnprops"><AdditionalIndex id="22220000-0000-0000-0000-000000000001"><Name>ПоАртикулу</Name><Table>Catalog.Товары</Table>
<IndexedFields><Field>Артикул</Field><Field>Code</Field></IndexedFields><AdditionalFields><Field>Description</Field></AdditionalFields></AdditionalIndex></AdditionalIndexes>"#;
        let v = additional_indexes_stream("Catalog", "5a77ed34-389a-45e7-85f4-1a2a7b95fd80", &el, src).unwrap();
        assert_eq!(norm(&v), IDX_IBCMD.trim_end());
    }

    const AGG_IBCMD: &str = r##"{0,
{9,
{5,
{0,"",
{"Pattern",
{"#",ae135932-4f94-44df-92c1-c91f15a92848}
},"",0},
{1,"",
{"Pattern",
{"N"}
},"",0},
{2,"",
{"Pattern",
{"N"}
},"",0},
{3,"{""#"",ae135932-4f94-44df-92c1-c91f15a92848,
{1,4b27c3c7-b8d1-42c8-9b69-b0a14ee343b9}
}",
{"Pattern",
{"B"}
},"",0},
{4,"{""#"",ae135932-4f94-44df-92c1-c91f15a92848,
{1,2994e175-6c8a-41aa-9095-96a080fbf3af}
}",
{"Pattern",
{"B"}
},"",0}
},
{2,5,0,0,1,1,2,2,3,3,4,4,
{1,2,
{2,0,5,
{"#",ae135932-4f94-44df-92c1-c91f15a92848,
{1,b309b8a5-8fe5-4cc4-b1b6-4db218dbdb56}
},
{"N",0},
{"N",1},
{"B",1},
{"B",0},0},
{2,1,5,
{"#",ae135932-4f94-44df-92c1-c91f15a92848,
{1,db2da9ec-4c6c-4ce4-be7a-cf1da89003c2}
},
{"N",0},
{"N",1},
{"B",0},
{"B",1},0}
},-1,1},
{0,0}
}
}"##;
    const IDX_IBCMD: &str = r##"{1,
{1,
{"#",4b3b32e1-14f6-4ce8-b4c4-1bc85a74237e,
{1,22220000-0000-0000-0000-000000000001,
{2,
{"#",07c5e7a4-56de-47f1-9895-724a499e8a8c,
{1,
{0,6a2dc040-b77f-467a-86c7-735fb825f1da}
}
},
{"#",07c5e7a4-56de-47f1-9895-724a499e8a8c,
{1,
{-2}
}
}
},
{1,
{"#",07c5e7a4-56de-47f1-9895-724a499e8a8c,
{1,
{-3}
}
}
},"ПоАртикулу",
{0,5a77ed34-389a-45e7-85f4-1a2a7b95fd80},1,00000000-0000-0000-0000-000000000000}
}
}
}"##;
}
