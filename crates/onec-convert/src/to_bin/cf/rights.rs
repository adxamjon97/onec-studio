//! The rights of a role (v8conv web/v8-cf-build.js rightsStream): `<id>.0` is
//! `{10, {n, ({1, ref, 0, mask}, {0, (right, 1 | -1)×k[, m, restrictions]})×n},
//! {n, {"name", "condition"}×n}, new objects, attributes, independent children, 4294967295}`.
use super::ctx::Ctx;
use super::data::r;
use super::record::rec_text;
use crate::to_bin::brace::{s, B};
use crate::to_bin::values::{kid, kids, t};
use crate::tree::parse::{self as xml, Element};
use serde_json::{Map, Value};

const ATTRIBUTE_TAG: &str = "03f171e8-326f-41c6-9fa5-932a0b12cddf";
const STD_TS: &str = "28db313d-dbc2-4b83-8c4a-d2aeee708062";
const UNSET: &str = "4294967295";

/// An interface right of 8.2, as the export names it.
const INTERFACE_RIGHTS: [(&str, &str); 1] = [("c6de80da-a4f7-4ce9-bbeb-0b00ea564ec1", "Use")];
/// The rights 8.5.4 adds to the configuration, in their order.
const CONFIGURATION_854_ADMIN_RIGHTS: [(&str, &str); 5] = [
    ("51ba8628-5990-4de9-8604-de8d39eb9ee3", "MainConfigurationChange"),
    ("dda4cf6e-2683-4236-aa92-4f5cbcca27a1", "MainConfigurationRead"),
    ("c5e68b78-9f70-4e1e-b125-2a438b18fa65", "ConfigurationExtensionsRead"),
    ("f2c94373-c301-4ac6-b5ac-15b3393f0e8a", "UsersRead"),
    ("978ef320-d570-419e-bb4b-216150a956b3", "Debug"),
];
const ACCOUNTING_DIMENSION_FAMILIES: [(&str, &str); 2] = [
    ("ExtDimension", "91162600-3161-4326-89a0-4a7cecd5092a"),
    ("ExtDimensionType", "b3b48b29-d652-47ab-9d21-7e06768c31b5"),
];

/// The right a derived one follows.
fn derived_right_base(name: &str) -> Option<&'static str> {
    Some(match name {
        "InteractiveDeletePredefinedData" => "InteractiveDelete",
        "InteractiveSetDeletionMarkPredefinedData" => "InteractiveSetDeletionMark",
        "InteractiveClearDeletionMarkPredefinedData" => "InteractiveClearDeletionMark",
        "InteractiveDeleteMarkedPredefinedData" => "InteractiveDeleteMarked",
        "ViewDataHistory" | "EditDataHistoryVersionComment" | "SwitchToDataHistoryVersion" => "View",
        _ => return None,
    })
}

fn is_window_mode(name: &str) -> bool {
    name == "AnalyticsSystemClient" || name.strip_prefix("MainWindowMode").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

fn configuration_role_default_right(name: &str, id: &str, profile: &str) -> bool {
    is_window_mode(name) || profile == "854" && CONFIGURATION_854_ADMIN_RIGHTS.iter().any(|(u, _)| *u == id)
}

fn kind_of(full: &str) -> String {
    full.split('.').step_by(2).collect::<Vec<_>>().join(".")
}

/// The code of a standard attribute, `-3` for `{-3}`.
pub(super) fn standard_attribute_code(kind: &str, name: &str) -> Option<String> {
    let codes = r(&["bag", "codes", &kind.replace('.', "/")]).as_object()?;
    codes.iter().find_map(|(k, v)| {
        let inner = k.strip_prefix("{-")?.strip_suffix('}')?;
        (!inner.is_empty() && inner.bytes().all(|b| b.is_ascii_digit()) && v.as_str() == Some(name)).then(|| k[1..k.len() - 1].to_string())
    })
}

fn accounting_dimension_slot(name: &str) -> Option<[String; 2]> {
    let digits = name.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let family = &name[..name.len() - digits.len()];
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    let tag = ACCOUNTING_DIMENSION_FAMILIES.iter().find(|(f, _)| *f == family)?.1;
    Some([(n - 1).to_string(), tag.to_string()])
}

fn find_key<'a>(m: &'a Map<String, Value>, name: &str) -> Option<&'a String> {
    m.iter().find(|(_, v)| v.as_str() == Some(name)).map(|(k, _)| k)
}

fn standard_attribute_right(ctx: &Ctx, full: &str, mask: &str) -> Option<B> {
    let pair = |a: &str, b: &str| B::L(vec![B::from(a), B::from(b)]);
    if let Some(i) = full.find(".StandardTabularSection.") {
        let owner_full = &full[..i];
        let rest: Vec<&str> = full[i + ".StandardTabularSection.".len()..].split('.').collect();
        let (section, attribute) = match rest.as_slice() {
            [s] => (*s, None),
            [s, "StandardAttribute", a] => (*s, Some(*a)),
            _ => return None,
        };
        let sections = r(&["consts", "STD_TABULAR", &kind_of(owner_full)]).as_object()?;
        let owner = ctx.ids.get(owner_full)?;
        let section_code = find_key(sections, section)?;
        let mut path = vec![pair(section_code, STD_TS)];
        if let Some(a) = attribute {
            let attributes = sections.get("attributes").and_then(Value::as_object)?;
            path.push(pair(find_key(attributes, a)?, ATTRIBUTE_TAG));
        }
        let mut out = vec![B::from("1"), B::from(owner), B::from(path.len())];
        out.extend(path);
        out.push(B::from(mask));
        return Some(B::L(out));
    }
    let i = full.rfind(".StandardAttribute.")?;
    let (owner_full, name) = (&full[..i], &full[i + ".StandardAttribute.".len()..]);
    if name.contains('.') {
        return None;
    }
    let owner = ctx.ids.get(owner_full)?;
    let kind = kind_of(owner_full);
    if let Some(code) = standard_attribute_code(&kind, name) {
        return Some(B::L(vec![B::from("1"), B::from(owner), B::from("1"), pair(&code, ATTRIBUTE_TAG), B::from(mask)]));
    }
    if kind != "AccountingRegister" {
        return None;
    }
    let slot = accounting_dimension_slot(name)?;
    Some(B::L(vec![B::from("1"), B::from(owner), B::from("2"), pair(&slot[0], ATTRIBUTE_TAG), pair(&slot[0], &slot[1]), B::from(mask)]))
}

fn right_condition(ctx: &mut Ctx, node: &Element, full: &str, kind: &str, where_: &str) -> B {
    let mut fields = Vec::new();
    for el in kids(Some(node), "field") {
        let name = t(Some(el), "");
        let id = ["Attribute", "Dimension", "Resource", "AddressingAttribute", "AccountingFlag", "ExtDimensionAccountingFlag", "TabularSection"]
            .iter()
            .find_map(|part| ctx.ids.get(&format!("{full}.{part}.{name}")).cloned());
        let code = if id.is_some() {
            None
        } else {
            standard_attribute_code(kind, &name).or_else(|| {
                (name == "DataVersion").then(|| match kind {
                    "Document" => Some("-6".to_string()),
                    "Catalog" => Some("-9".to_string()),
                    _ => None,
                }).flatten()
            })
        };
        match (id, code) {
            (Some(id), _) => fields.push(B::L(vec![B::L(vec![B::from("0")]), B::L(vec![B::from("0"), B::from(id)])])),
            (None, Some(code)) => fields.push(B::L(vec![B::L(vec![B::from("0")]), B::L(vec![B::from(code)])])),
            _ => ctx.note(format!("{where_}: поле ограничения {full}.{name}")),
        }
    }
    let condition = kid(Some(node), "condition").map(|c| c.text.clone()).unwrap_or_default();
    let mut out = vec![B::from("1"), s(rec_text(&condition)), B::from(fields.len())];
    out.extend(fields);
    B::L(out)
}

fn is_true(el: &Element, tag: &str) -> bool {
    t(Some(el), tag) == "true"
}

fn tok_eq(v: &B, x: &str) -> bool {
    matches!(v, B::T(t) if t == x)
}

/// Builds the record from Rights.xml; `None` when the XML is not a role's rights.
pub fn rights_tree(ctx: &mut Ctx, xml_text: &str, where_: &str, adopted_role: bool) -> Option<B> {
    let doc = xml::parse(xml_text).ok()?;
    let doc = &doc;
    let names_all = r(&["rights", "names"]);
    let order_configuration: Vec<String> = r(&["rights", "order", "Configuration"])
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let legacy = ctx.config_compatibility > 0 && ctx.config_compatibility < 80300;
    let mut legacy_fields_only = false;
    let attributes_by_default = t(Some(doc), "setForAttributesByDefault");
    let default_attributes = attributes_by_default == "true";
    let default_new = is_true(doc, "setForNewObjects");
    let mut list: Vec<B> = Vec::new();
    for o in kids(Some(doc), "object") {
        let full = t(Some(o), "name");
        let kind = kind_of(&full);
        let rights = kids(Some(o), "right");
        let configuration854 = kind == "Configuration" && ctx.profile == "854";
        let adopted_configuration = kind == "Configuration" && adopted_role && ctx.fresh_extension_import;
        let owned_configuration = kind == "Configuration" && !adopted_role && ctx.fresh_extension_import;
        if owned_configuration && rights.is_empty() {
            continue;
        }
        let last = kind.rsplit('.').next().unwrap_or("");
        let part = kind.contains('.')
            && matches!(last, "Attribute" | "TabularSection" | "Dimension" | "Resource" | "StandardAttribute" | "StandardTabularSection" | "AccountingFlag" | "ExtDimensionAccountingFlag" | "AddressingAttribute");
        let any_false = rights.iter().any(|r| t(Some(r), "value") == "false");
        let subsystem_chain = kind.split('.').all(|p| p == "Subsystem");
        let mut mask = if default_new && !part && any_false {
            "0"
        } else if subsystem_chain {
            if any_false { "3" } else { "0" }
        } else if part && default_attributes && any_false {
            "1"
        } else {
            "3"
        };
        let explicit_window_modes = !adopted_configuration && !owned_configuration && kind == "Configuration" && !default_new && !rights.is_empty();
        if explicit_window_modes {
            mask = "0";
        }
        if legacy
            && rights.iter().any(|right| {
                kids(Some(right), "restrictionByCondition")
                    .iter()
                    .any(|c| !kids(Some(c), "field").is_empty() && t(Some(c), "condition").is_empty())
            })
        {
            legacy_fields_only = true;
            mask = "0";
        }
        let kind_names = names_all.get(kind.as_str()).and_then(Value::as_object);
        if mask == "3"
            && !part
            && !default_new
            && !rights.iter().any(|r| {
                t(Some(r), "value") == "false" && !kids(Some(r), "restrictionByCondition").iter().any(|c| !t(Some(c), "condition").is_empty())
            })
        {
            let given: Vec<String> = rights.iter().map(|r| t(Some(r), "name")).collect();
            if kind_names.is_some_and(|kn| {
                kn.values().filter_map(Value::as_str).any(|n| derived_right_base(n).is_some_and(|base| given.iter().any(|g| g == base) && !given.iter().any(|g| g == n)))
            }) {
                mask = "0";
            }
        }
        if adopted_configuration || owned_configuration {
            mask = "3";
        } else if mask == "3" && ctx.skeleton_release() <= 25 {
            // ibcmd 8.3.25 stores every object row under mask 0
            mask = "0";
        }
        let h = if full.contains(".StandardAttribute.") || full.contains(".StandardTabularSection.") {
            match standard_attribute_right(ctx, &full, mask) {
                Some(h) => h,
                None => {
                    ctx.note(format!("{where_}: права стандартного реквизита {full} не собираются"));
                    continue;
                }
            }
        } else {
            let Some(id) = ctx.ids.get(&full).cloned() else {
                ctx.note(format!("{where_}: объект прав {full}"));
                continue;
            };
            B::L(vec![B::from("1"), B::from(id), B::from("0"), B::from(mask)])
        };
        let parts: Vec<&str> = kind.split('.').collect();
        let lookup = if parts.len() >= 3 && subsystem_chain {
            "Subsystem.Subsystem".to_string()
        } else if kind.ends_with(".TabularSection.Attribute") || kind.ends_with(".StandardTabularSection.StandardAttribute") {
            "Catalog.TabularSection.Attribute".to_string()
        } else if kind.ends_with(".TabularSection") || kind.ends_with(".StandardTabularSection") {
            "Catalog.TabularSection".to_string()
        } else {
            kind.strip_suffix(".StandardAttribute").map(|k| format!("{k}.Attribute")).unwrap_or_else(|| kind.clone())
        };
        let mut names: Vec<(String, String)> = if kind == "Interface" && kind_names.is_none() {
            INTERFACE_RIGHTS.iter().map(|(u, n)| (u.to_string(), n.to_string())).collect()
        } else {
            kind_names
                .or_else(|| names_all.get(lookup.as_str()).and_then(Value::as_object))
                .or_else(|| names_all.get("Catalog.Attribute").and_then(Value::as_object))
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
                .unwrap_or_default()
        };
        if configuration854 {
            for (u, n) in CONFIGURATION_854_ADMIN_RIGHTS {
                match names.iter_mut().find(|(k, _)| k == u) {
                    Some(e) => e.1 = n.to_string(),
                    None => names.push((u.to_string(), n.to_string())),
                }
            }
        }
        let by_name = |n: &str| names.iter().find(|(_, v)| v == n).map(|(k, _)| k.clone());
        let mut b: Vec<B> = vec![B::from("0")];
        let mut restr: Vec<B> = Vec::new();
        for right in &rights {
            let n = t(Some(right), "name");
            let Some(u) = by_name(&n) else {
                ctx.note(format!("{where_}: право {n} у {kind}"));
                continue;
            };
            b.push(B::from(u.as_str()));
            b.push(B::from(if t(Some(right), "value") == "true" { "1" } else { "-1" }));
            let cl = kids(Some(right), "restrictionByCondition");
            if !cl.is_empty() {
                let mut conditions: Vec<B> = cl.iter().map(|c| right_condition(ctx, c, &full, &kind, where_)).collect();
                if legacy && cl.iter().all(|c| !kids(Some(c), "field").is_empty() && t(Some(c), "condition").is_empty()) {
                    conditions.insert(0, B::L(vec![B::from("1"), s(""), B::from("0")]));
                }
                let mut inner = vec![B::from(conditions.len())];
                inner.extend(conditions);
                restr.push(B::L(vec![B::from(u.as_str()), B::L(inner)]));
            }
        }
        if adopted_configuration || owned_configuration {
            let mut supplied: Vec<(String, String)> = Vec::new();
            let set = |sup: &mut Vec<(String, String)>, k: &str, v: &str| match sup.iter_mut().find(|(x, _)| x == k) {
                Some(e) => e.1 = v.to_string(),
                None => sup.push((k.to_string(), v.to_string())),
            };
            let administration = by_name("Administration");
            let data_administration = by_name("DataAdministration");
            for pair in b[1..].chunks(2) {
                let (B::T(id), B::T(value)) = (&pair[0], &pair[1]) else { continue };
                set(&mut supplied, id, value);
                if !owned_configuration {
                    continue;
                }
                if Some(id) == administration.as_ref() && value == "1" {
                    if let Some(d) = &data_administration {
                        set(&mut supplied, d, "1");
                    }
                }
                if Some(id) == data_administration.as_ref() && value == "-1" {
                    if let Some(a) = &administration {
                        set(&mut supplied, a, "-1");
                    }
                }
            }
            let mut order = order_configuration.clone();
            if configuration854 {
                let at = order.iter().position(|n| n == "ExclusiveModeTerminationAtSessionStart").map_or(0, |i| i + 1);
                for (k, (_, n)) in CONFIGURATION_854_ADMIN_RIGHTS.iter().enumerate() {
                    order.insert(at + k, n.to_string());
                }
            }
            let mut nb = vec![B::from("0")];
            for name in &order {
                let id = by_name(name);
                let id_s = id.clone().unwrap_or_default();
                if let Some((_, v)) = supplied.iter().find(|(k, _)| Some(k) == id.as_ref()) {
                    nb.push(B::from(id_s.as_str()));
                    nb.push(B::from(v.as_str()));
                } else if adopted_configuration {
                    nb.push(B::from(id_s.as_str()));
                    nb.push(B::from("2"));
                } else if configuration_role_default_right(name, &id_s, &ctx.profile) {
                    nb.push(B::from(id_s.as_str()));
                    nb.push(B::from(if default_new { "1" } else { "-1" }));
                }
            }
            b = nb;
        }
        if configuration854
            && !ctx.ext
            && doc.attr("version") == Some("2.22")
            && rights.iter().any(|r| t(Some(r), "name") == "Administration" && (t(Some(r), "value") == "true") != default_new)
        {
            let supplied: Vec<String> = rights.iter().map(|r| t(Some(r), "name")).collect();
            for (u, n) in CONFIGURATION_854_ADMIN_RIGHTS {
                if !supplied.iter().any(|x| x == n) {
                    b.push(B::from(u));
                    b.push(B::from(if default_new { "1" } else { "-1" }));
                }
            }
        }
        let has = |b: &[B], u: &str| b.iter().any(|x| tok_eq(x, u));
        if mask == "3" && !kind.starts_with("Subsystem") {
            let listed: Vec<String> = rights.iter().map(|r| t(Some(r), "name")).collect();
            for (u, n) in &names {
                if let Some(base) = derived_right_base(n) {
                    if listed.iter().any(|l| l == base) && !listed.iter().any(|l| l == n) && !has(&b, u) {
                        b.push(B::from(u.as_str()));
                        b.push(B::from("2"));
                    }
                }
            }
        }
        if kind == "Configuration" && mask == "0" {
            for (u, n) in &names {
                if has(&b, u) || !is_window_mode(n) {
                    continue;
                }
                if explicit_window_modes {
                    b.push(B::from(u.as_str()));
                    b.push(B::from("-1"));
                } else if default_new {
                    b.push(B::from(u.as_str()));
                    b.push(B::from("1"));
                }
            }
        }
        if !restr.is_empty() {
            b[0] = B::from("1");
            let count = (b.len() - 1) / 2;
            b.insert(1, B::from(count));
            b.push(B::from(restr.len()));
            b.extend(restr);
        }
        list.push(B::L(vec![h, B::L(b)]));
    }
    let tpl: Vec<B> = kids(Some(doc), "restrictionTemplate")
        .iter()
        .map(|tp| {
            let condition = kid(Some(tp), "condition").map(|c| c.text.clone()).unwrap_or_default();
            B::L(vec![s(t(Some(tp), "name")), s(rec_text(&condition))])
        })
        .collect();
    let flag = |tag: &str, f: &str| B::from(if is_true(doc, tag) { "1" } else { f });
    let attribute_flag = if default_attributes { "1" } else if attributes_by_default == "false" { UNSET } else { "0" };
    if ctx.skeleton_release() <= 25 {
        // ibcmd 8.3.25 lists the rows from the last object of the XML back (a hash table's order:
        // exact for short roles, longer ones may differ in a few rows)
        list.reverse();
    }
    let mut objects = vec![B::from(list.len())];
    objects.extend(list);
    let mut templates = vec![B::from(tpl.len())];
    templates.extend(tpl);
    Some(B::L(vec![
        B::from(if legacy_fields_only { "8" } else { "10" }),
        B::L(objects),
        B::L(templates),
        flag("setForNewObjects", UNSET),
        B::from(attribute_flag),
        flag("independentRightsOfChildObjects", "0"),
        B::from(UNSET),
    ]))
}

pub fn rights_stream(ctx: &mut Ctx, file: &str, stream: &str, where_: &str, adopted: bool) {
    let Some(src) = ctx.file_str(file) else { return };
    match rights_tree(ctx, &src, where_, adopted) {
        Some(tree) => super::build::emit(ctx, stream, &tree),
        None => ctx.note(format!("{where_}: не разобраны права {file}")),
    }
}
