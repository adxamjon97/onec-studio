//! The descriptor of a record: its element with InternalInfo, Properties and ChildObjects as normalized
//! lines (v8-cf-export.js elementLines, internalBlock, internalLines).
use super::conv::*;
use super::ctx::Ctx;
use super::prop::*;
use super::rec::{at, belong, is_digits, is_uuid, so, st, sv, tok, Rec};
use super::rules::rules_of;
use crate::to_bin::brace::B;
use crate::to_bin::cf::data::r;
use serde_json::{Map, Value};
use std::collections::HashMap;
use crate::from_bin::Val;

const EXTENSION_ACTIONS: &[&str] = &["Error", "Warning", "Ignore", "Auto"];
const LEGACY_EXTENSION_POLICY_XML: &str = "<DefaultExtensionPropertyCheckAction>Error</DefaultExtensionPropertyCheckAction>\n<TypeReductionByConfigurationExtensionMode>TransformValues</TypeReductionByConfigurationExtensionMode>\n<ActionOnExtendedConfigurationObjectsMissing>\n<xr:ExtendedObject>Error</xr:ExtendedObject>\n<xr:CheckedObject>Error</xr:CheckedObject>\n<xr:NotifiedObject>Error</xr:NotifiedObject>\n<xr:AdoptedObject>Error</xr:AdoptedObject>\n</ActionOnExtendedConfigurationObjectsMissing>";

/// derivedId(seed): a stable id of a generated object the record does not hold (FNV-1a in four rounds).
pub fn derived_id(seed: &str) -> String {
    let units: Vec<u16> = seed.encode_utf16().collect();
    let mut hex = String::new();
    for round in 0..4u32 {
        let mut h: u32 = 0x811c9dc5 ^ round;
        for &c in &units {
            h ^= c as u32;
            h = h.wrapping_mul(0x01000193);
        }
        hex.push_str(&format!("{h:08x}"));
    }
    let v = u8::from_str_radix(&hex[16..17], 16).unwrap_or(0) & 3;
    format!("{}-{}-5{}-{}{}-{}", &hex[0..8], &hex[8..12], &hex[13..16], &"89ab"[v as usize..v as usize + 1], &hex[17..20], &hex[20..32])
}

/// The ValueKey ids of a legacy constant: SHA-1 of the id's bytes and the suffix, as a v5 UUID.
pub fn constant_value_key_id(id: &str, suffix: &str) -> String {
    let hex = id.replace('-', "");
    let mut data: Vec<u8> = (0..16).map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2).unwrap_or("0"), 16).unwrap_or(0)).collect();
    data.extend(suffix.bytes());
    let h = crate::to_bin::cf::build::sha1(&data);
    let mut b: Vec<u8> = h[..16].to_vec();
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    let k: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &k[0..8], &k[8..12], &k[12..16], &k[16..20], &k[20..32])
}

pub fn internal_lines(tpl: &str, rec: &Rec, owner: Option<&str>, kind: &str) -> Option<String> {
    if tpl.is_empty() || tpl == "-" {
        return None;
    }
    let mut ok = true;
    let t = crate::re!(r"\{@([^}]*)\}").replace_all(tpl, |c: &regex::Captures| {
        let p = &c[1];
        if p == "id" {
            return rec.id.clone();
        }
        match tok(at(rec, p)) {
            Some(v) if is_uuid(v) => v.to_string(),
            _ => {
                ok = false;
                c[0].to_string()
            }
        }
    });
    let mut t = t.replace("{name}", &rec.name).replace("{owner}", owner.unwrap_or(""));
    if kind == "Constant" {
        t = crate::re!(r"<xr:(TypeId|ValueId)>\{\?[^}]*\}</xr:(TypeId|ValueId)>")
            .replace_all(&t, |c: &regex::Captures| {
                if c[1] != c[2] {
                    return c[0].to_string();
                }
                let suffix = if &c[1] == "TypeId" { "typeId" } else { "valueId" };
                format!("<xr:{0}>{1}</xr:{0}>", &c[1], constant_value_key_id(&rec.id, suffix))
            })
            .into_owned();
    }
    t = crate::re!(r"<xr:ClassId>\{\?([0-9a-f-]{36})\}</xr:ClassId>").replace_all(&t, "<xr:ClassId>$1</xr:ClassId>").into_owned();
    let mut n = 0;
    t = crate::re!(r"\{\?[^}]*\}")
        .replace_all(&t, |_: &regex::Captures| {
            let id = derived_id(&format!("{}:{n}", rec.id));
            n += 1;
            id
        })
        .into_owned();
    ok.then_some(t)
}

fn pstate(path: &[&str]) -> &'static Value {
    let mut p = vec!["pstate"];
    p.extend_from_slice(path);
    r(&p)
}

fn state_property_names(kind: &str, rules: &Value, state: &str) -> Map<String, Value> {
    let mut names = pstate(&["names", kind]).as_object().cloned().unwrap_or_default();
    if state != "4" {
        return names;
    }
    if let Some(props) = rules.get("props").and_then(Value::as_object) {
        for (tag, rule) in props {
            let mut pr = rule.get("presence");
            while let Some(p) = pr.filter(|p| p.is_object()) {
                if let Some(id) = p.get("path").and_then(Value::as_str).and_then(|x| x.strip_prefix("@ps:")) {
                    if !names.get(id).is_some_and(|v| v.as_str().is_some_and(|s| !s.is_empty())) {
                        names.insert(id.into(), Value::String(tag.clone()));
                    }
                }
                pr = p.get("adopted");
            }
        }
    }
    names
}

pub fn internal_block(ctx: &Ctx, kind: &str, rules: &Value, rec: &Rec, owner: Option<&str>, notes: &mut Vec<String>, where_: &str) -> Option<String> {
    let tpl = rules.get("internal").and_then(Value::as_str).unwrap_or("-");
    let mut gen: Vec<String> = Vec::new();
    let tg = rules.get("internalGen").and_then(Value::as_str).and_then(|g| internal_lines(g, rec, owner, kind));
    let inner = |t: &str| -> Vec<String> {
        let l: Vec<&str> = t.split(NL).collect();
        if l.len() < 2 { vec![] } else { l[1..l.len() - 1].iter().map(|s| s.to_string()).collect() }
    };
    if let Some(tg) = tg.filter(|t| !t.is_empty()) {
        gen = inner(&tg);
    } else if tpl != "-" && tpl != "<InternalInfo/>" {
        match internal_lines(tpl, rec, owner, kind) {
            None => notes.push(format!("{where_}: InternalInfo не переведён")),
            Some(t) => gen = inner(&t),
        }
    }
    let names = pstate(&["names", kind]);
    let order: Vec<&str> = pstate(&["order", kind]).as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let nb = rec.nb;
    let mut ps: Vec<(String, String)> = Vec::new();
    let counted = tok(nb.get(6)).is_some_and(is_digits);
    let not_own = so(nb.get(5)) != "0";
    if counted && not_own {
        let n: usize = tok(nb.get(6)).unwrap().parse().unwrap_or(0);
        let mut seen = std::collections::HashSet::new();
        let mut notify: Option<Map<String, Value>> = None;
        for q in 0..n {
            let id = nb.get(7 + 2 * q).map(super::rec::js_str).unwrap_or_else(|| "undefined".into());
            let code = nb.get(8 + 2 * q).map(super::rec::js_str).unwrap_or_else(|| "undefined".into());
            if !seen.insert(id.clone()) {
                continue;
            }
            let st = pstate(&["states", &code]).as_str();
            let mut name = names.get(&id).and_then(Value::as_str).map(str::to_string);
            if code == "4" {
                let nn = notify.get_or_insert_with(|| state_property_names(kind, rules, "4"));
                name = nn.get(&id).and_then(Value::as_str).map(str::to_string);
            }
            if let (Some(st), Some(name)) = (st, name.filter(|n| !n.is_empty())) {
                ps.push((name, st.into()));
            }
        }
    }
    if kind == "Subsystem" && counted && not_own && !ps.iter().any(|x| x.0 == "CommandInterface") {
        ps.push(("CommandInterface".into(), "Extended".into()));
    }
    let type_tag = if kind == "CommonCommand" { "CommandParameterType" } else { "Type" };
    let type_id = extended_type_property(kind, type_tag);
    let rule_conv = rules.get("props").and_then(|p| p.get(type_tag)).and_then(|p| p.get("conv")).and_then(Value::as_str);
    if ctx.ext && (extended_type(nb, type_id, None).is_some() || extended_type(nb, type_id, Some("4")).is_some()) {
        ps.retain(|s| s.0 != type_tag);
        ps.push((type_tag.into(), "MultiState".into()));
    } else if ctx.ext && ctx.profile == "854" && tok(nb.get(5)) == Some("1") && rule_conv == Some("type") && type_checked_pub(nb, type_id.unwrap_or("")) && type_checked_manually_pub(nb, type_id.unwrap_or("")) {
        ps.retain(|s| s.0 != type_tag);
        ps.push((type_tag.into(), "CheckedManual".into()));
    }
    let property_order: Vec<&str> = rules.get("order").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let state_order = |name: &str| -> i64 {
        let pl = property_order.len() as i64;
        if kind == "Form" && name == "UseInInterfaceCompatibilityMode" {
            return pl + 1 + order.len() as i64;
        }
        match property_order.iter().position(|x| *x == name) {
            Some(p) => p as i64,
            None => pl + 1 + order.iter().position(|x| *x == name).map_or(-1, |p| p as i64),
        }
    };
    ps.sort_by_key(|a| state_order(&a.0));
    for (n, s) in &ps {
        gen.extend(["<xr:PropertyState>".to_string(), format!("<xr:Property>{n}</xr:Property>"), format!("<xr:State>{s}</xr:State>"), "</xr:PropertyState>".into()]);
    }
    if !gen.is_empty() {
        let mut out = vec!["<InternalInfo>".to_string()];
        out.extend(gen);
        out.push("</InternalInfo>".into());
        return Some(out.join(NL));
    }
    let fr = pstate(&["frames", &format!("{}:{}:{kind}", ctx.fmt, if ctx.ext { "cfe" } else { "cf" })]);
    let key = format!("b{}{}", so(nb.get(5)), counted && tok(nb.get(6)).and_then(|t| t.parse::<u64>().ok()).unwrap_or(0) > 0);
    let b5 = tok(nb.get(5));
    if ctx.ext && matches!(kind, "WebService" | "WebService/Operation" | "XDTOPackage") && b5 != Some("1") {
        return None;
    }
    if ctx.ext && matches!(kind, "FunctionalOption" | "StyleItem") && b5 == Some("0") {
        return None;
    }
    if ctx.ext && ctx.profile == "854" && kind == "SessionParameter" && b5 == Some("0") {
        return None;
    }
    if ctx.ext && ctx.profile == "854" && kind == "CommonTemplate" && b5 == Some("1") {
        return Some("<InternalInfo/>".into());
    }
    let f = fr.get(&key).and_then(Value::as_str).unwrap_or(if tpl == "-" || !ctx.ext { "absent" } else { "empty" });
    if ctx.ext && b5 == Some("1") && (kind == "EventSubscription" || kind == "ScheduledJob" || kind.ends_with("/Command") && rec.sig.ends_with(">9/13")) {
        return Some("<InternalInfo/>".into());
    }
    (f == "empty").then(|| "<InternalInfo/>".into())
}

fn possible_value(tag: &str, v: Option<String>) -> Option<String> {
    let v = v?;
    let Some(allowed) = r(&["valueClasses", tag]).as_array() else { return Some(v) };
    let allowed: Vec<&str> = allowed.iter().filter_map(Value::as_str).collect();
    let Some(m) = crate::re!(r"^<([^>\s]+)>([^<\n]*)</([^>\s]+)>$").captures(&v).filter(|m| m[1] == m[3]) else { return Some(v) };
    let x = &m[2];
    let c = if x == "true" || x == "false" { "bool" } else if crate::re!(r"^-?\d+(\.\d+)?$").is_match(x) { "num" } else { "text" };
    if tag.ends_with("Form") && !x.contains('.') && !x.starts_with('?') && !is_uuid(x) {
        return Some(format!("<{tag}/>"));
    }
    if allowed.contains(&c) || c == "num" && allowed.contains(&"text") {
        return Some(v);
    }
    Some(format!("<{tag}/>"))
}

fn from_other_shapes(ctx: &Ctx, kind: &str, rec: &Rec, p: &str) -> Option<String> {
    let k = r(&["kinds", &ctx.fmt, kind]).as_object()?;
    let mine: Vec<&str> = rec.sig.split('>').collect();
    let mut near: Vec<(usize, &String)> = k
        .keys()
        .filter(|s| **s != rec.sig)
        .map(|s| {
            let a: Vec<&str> = s.split('>').collect();
            (a.iter().zip(&mine).filter(|(x, y)| x == y).count(), s)
        })
        .collect();
    near.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, s) in near {
        let Some(q) = k[s].get("props").and_then(|ps| ps.get(p)) else { continue };
        if matches!(q.get("conv").and_then(Value::as_str), Some("const" | "unknown")) {
            continue;
        }
        if let Some(x) = property(p, q, rec, ctx) {
            return Some(x);
        }
    }
    None
}

fn legacy_missing_property_rules(kind: &str, sig: &str) -> Option<HashMap<String, String>> {
    let layout = format!("{kind} {sig}");
    let d: &[(&str, &str)] = match layout.as_str() {
        "InformationRegister 15/26>0/2" => &[
            ("UseStandardCommands", "true"), ("AuxiliaryRecordForm", ""), ("AuxiliaryListForm", ""), ("EnableTotalsSliceFirst", "false"),
            ("EnableTotalsSliceLast", "false"), ("RecordPresentation", ""), ("ExtendedRecordPresentation", ""), ("ListPresentation", ""),
            ("ExtendedListPresentation", ""), ("Explanation", ""), ("DataHistory", "DontUse"), ("UpdateDataHistoryImmediatelyAfterWrite", "false"),
        ],
        "AccumulationRegister 14/21>0/2" => &[("UseStandardCommands", "true"), ("AuxiliaryListForm", ""), ("ListPresentation", ""), ("ExtendedListPresentation", ""), ("Explanation", "")],
        "Catalog/TabularSection 1/3>2/6>0/2" => &[("ToolTip", ""), ("FillChecking", "DontCheck")],
        "ChartOfCharacteristicTypes 11/37>0/2" => &[("ChoiceDataGetModeOnInputByString", "Directly")],
        "ChartOfAccounts 30/54>0/2" => &[("DataHistory", "DontUse"), ("UpdateDataHistoryImmediatelyAfterWrite", "false"), ("ExecuteAfterWriteDataHistoryVersionProcessing", "false")],
        "ChartOfAccounts/Attribute 1/4>27/23>2/3" | "Task/Attribute 1/4>27/23>2/3" | "BusinessProcess/Attribute 1/4>27/23>2/3" => &[("DataHistory", "Use")],
        "Task 31/49" | "BusinessProcess 28/46" => &[("DataHistory", "DontUse"), ("UpdateDataHistoryImmediatelyAfterWrite", "false")],
        "AccountingRegister/Dimension 6/7>25/21>2/3" | "AccountingRegister/Resource 2/6>25/21>2/3" | "AccountingRegister/Attribute 2/4>25/21>2/3" => &[("CreateOnInput", "Auto")],
        _ => &[],
    };
    let line = |t: &str, v: &str| if v.is_empty() { format!("<{t}/>") } else { format!("<{t}>{v}</{t}>") };
    if !d.is_empty() {
        return Some(d.iter().map(|(t, v)| (t.to_string(), line(t, v))).collect());
    }
    const REG: &[&str] = &[
        "InformationRegister/Resource 5/4>10/2>2/3", "InformationRegister/Attribute 2/4>10/2>2/3", "InformationRegister/Dimension 8/7>10/2>2/3",
        "AccumulationRegister/Resource 4/3>10/2>2/3", "AccumulationRegister/Attribute 2/4>10/2>2/3", "AccumulationRegister/Dimension 6/6>10/2>2/3",
    ];
    if !REG.contains(&layout.as_str()) {
        return None;
    }
    let mut m: HashMap<String, String> = [
        ("PasswordMode", "false"), ("Format", ""), ("EditFormat", ""), ("ToolTip", ""), ("MarkNegatives", "false"), ("Mask", ""), ("MultiLine", "false"),
        ("ExtendedEdit", "false"), ("FillChecking", "DontCheck"), ("ChoiceFoldersAndItems", "Items"), ("ChoiceParameterLinks", ""),
        ("ChoiceParameters", ""), ("QuickChoice", "Auto"), ("CreateOnInput", "Auto"), ("ChoiceForm", ""), ("LinkByType", ""), ("ChoiceHistoryOnInput", "Auto"),
    ]
    .iter()
    .map(|(t, v)| (t.to_string(), line(t, v)))
    .collect();
    m.insert("MinValue".into(), "<MinValue xsi:nil=\"true\"/>".into());
    m.insert("MaxValue".into(), "<MaxValue xsi:nil=\"true\"/>".into());
    if kind.starts_with("InformationRegister/") {
        m.insert("FillFromFillingValue".into(), "<FillFromFillingValue>false</FillFromFillingValue>".into());
        m.insert("FillValue".into(), "<FillValue xsi:nil=\"true\"/>".into());
    }
    Some(m)
}

fn standard_tabular_slot(kind: &str, sig: &str) -> Option<&'static str> {
    match (kind, sig) {
        ("ChartOfAccounts", "30/54>0/2" | "32/57>0/2") => Some(".1.39"),
        ("ChartOfCalculationTypes", "33/60>0/2" | "35/63>0/2") => Some(".1.44"),
        _ => None,
    }
}

/// The descriptor's element as normalized lines (joined by NL).
#[allow(clippy::too_many_arguments)] // the export's context of one element, passed through as the JS original does
pub fn element_lines(ctx: &Ctx, kind: &str, rec: &mut Rec, owner: Option<&str>, notes: &mut Vec<String>, where_: &str, children: &[String], owner_kind: &str) -> String {
    let rules = rules_of(&ctx.profile, kind, &rec.sig, !ctx.ext);
    let tag = kind.rsplit('/').next().unwrap_or(kind);
    let mut out = vec![format!("<{tag} uuid=\"{}\">", rec.id)];
    rec.kind = kind.to_string();
    let Some(rules) = rules else {
        notes.push(format!("{where_}: нет правил для {kind} {}", rec.sig));
        out.extend(["<Properties>".to_string(), format!("<Name>{}</Name>", esc(&rec.name)), "</Properties>".into(), format!("</{tag}>")]);
        return out.join(NL);
    };
    let props = rules.get("props").and_then(Value::as_object).cloned().unwrap_or_default();
    let nb = rec.nb;
    if ctx.ext && tok(nb.first()) == Some("4") && tok(nb.get(5)) == Some("1") {
        let cci = extension_check_count_index(nb);
        let ai = extension_object_action_index(nb);
        let check_count = cci.and_then(|i| nb.get(i));
        let action_written = ai.and_then(|i| nb.get(i));
        let action_ok = action_written.and_then(|a| tok(Some(a))).is_some_and(|a| matches!(a, "0" | "1" | "2" | "3"));
        if check_count.is_some() && (ai.is_none() || !action_ok) {
            notes.push(format!("{where_}: повреждён блок ручных проверок свойств"));
        } else if ctx.profile != "854" && (check_count.and_then(|c| tok(Some(c))).and_then(|c| c.parse::<f64>().ok()).unwrap_or(0.0) > 0.0 || action_written.is_some_and(|a| sv(a) != "3")) {
            notes.push(format!("{where_}: ручные проверки свойств или политика отсутствующего объекта требуют формат XML 2.22"));
        } else if let (Some(c), Some(a)) = (cci, ai) {
            if a > c + 1 {
                let type_tag = if kind == "CommonCommand" { "CommandParameterType" } else { "Type" };
                let type_id = extended_type_property(kind, type_tag).unwrap_or("");
                let can = props.get(type_tag).and_then(|p| p.get("conv")).and_then(Value::as_str) == Some("type") && type_checked_pub(nb, type_id);
                if let Some(u) = nb[c + 1..a.min(nb.len())].iter().find(|id| !can || tok(Some(id)) != Some(type_id)) {
                    notes.push(format!("{where_}: не переведена ручная проверка свойства {}", super::rec::js_str(u)));
                }
            }
        }
    }
    if let Some(ii) = internal_block(ctx, kind, rules, rec, owner, notes, where_) {
        out.push(ii);
    }
    out.push("<Properties>".into());
    if let Some(t) = props.get("Type") {
        let tx = property("Type", t, rec, ctx);
        rec.type_xml = Some(tx.unwrap_or_default());
    }
    let rec: &Rec = rec;
    let header = (!ctx.ext && st(rec.nb.get(2)) == Some(rec.name.as_str())).then_some(rec.nb);
    let legacy_picture = !ctx.ext && kind == "CommonPicture" && rec.sig == "2/3";
    let legacy_defaults = if ctx.ext { None } else { legacy_missing_property_rules(kind, &rec.sig) };
    let char_tab_attr = !ctx.ext && kind == "ChartOfCharacteristicTypes/Attribute" && owner_kind == "ChartOfCharacteristicTypes/TabularSection";
    let mut missing: Vec<String> = Vec::new();
    let mut done: HashMap<String, Option<String>> = HashMap::new();
    let order: Vec<String> = rules.get("order").and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let bel = || belong(rec).map(sv).unwrap_or_else(|| "undefined".into());
    for p in &order {
        let p = p.as_str();
        let rule = props.get(p);
        if rule.and_then(|r| r.get("extensionOnly")).is_some_and(truthy) && !ctx.ext {
            continue;
        }
        if legacy_picture && (p == "AvailabilityForChoice" || p == "AvailabilityForAppearance") {
            out.push(format!("<{p}>false</{p}>"));
            continue;
        }
        if p == "ExtendedPresentation" && kind == "Form" {
            if let Some(ft) = props.get("FormType") {
                if ft.get("conv").and_then(Value::as_str) == Some("const") && ft.get("value").and_then(Value::as_str).is_some_and(|v| v.contains("Ordinary")) && !crate::re!(r"^(DataProcessors|Reports)/").is_match(where_) {
                    continue;
                }
            }
        }
        if !ctx.ext && matches!(p, "ObjectBelonging" | "ExtendedConfigurationObject" | "ConfigurationExtensionPurpose" | "KeepMappingToExtendedConfigurationObjectsByIDs") {
            continue;
        }
        if kind == "StyleItem" && ctx.ext && tok(belong(rec)) == Some("1") && (p == "Value" || p == "Type" && ctx.profile == "854" && type_property_state(rec.nb, STYLE_ITEM_TYPE_PROPERTY).is_none()) {
            continue;
        }
        if p == "FillValue" && ctx.ext && crate::re!(r"^(Task|BusinessProcess)/Attribute$").is_match(kind) && bel() == "1" {
            continue;
        }
        if char_tab_attr && matches!(p, "Use" | "FillFromFillingValue" | "FillValue") {
            continue;
        }
        if p == "FillFromFillingValue" || p == "FillValue" {
            let tabular = where_.contains("TabularSection");
            if crate::re!(r"^(DataProcessor|Report)/").is_match(kind) && (!tabular || ctx.ext && bel() == "1") {
                continue;
            }
        }
        let type_property = extended_type_property(kind, p);
        let multi_type = type_property.is_some() && ctx.ext && extended_type(rec.nb, type_property, None).is_some();
        if p == "Type" && !member_type_visible(ctx.ext, kind, rec) {
            continue;
        }
        let rpath = rule.and_then(|r| r.get("path")).and_then(Value::as_str).unwrap_or("");
        if let Some(oc) = rule.and_then(|r| r.get("omitCell")).filter(|x| !x.is_null()) {
            if tok(at(rec, rpath)).is_some_and(|v| Some(v) == oc.as_str()) {
                continue;
            }
        }
        if p == "BinaryDataStorageLocationUse" && rule.is_some() && super::rec::sat(rec, rpath) == "0" {
            continue;
        }
        if p == "StandardAttributes" && !ctx.ext && (kind == "InformationRegister" && rec.sig == "15/26>0/2" || kind == "Catalog/TabularSection" && rec.sig == "1/3>2/6>0/2") {
            continue;
        }
        if p == "StandardAttributes" && rule.and_then(|r| r.get("conv")).and_then(Value::as_str) == Some("stdattrs") && rpath.ends_with(".1") {
            let slot = at(rec, &rpath[..rpath.len() - 2]);
            if slot.and_then(|s| s.list()).is_some_and(|l| l.len() == 1 && tok(l.first()) == Some("0")) {
                continue;
            }
        }
        if p == "StandardTabularSections" && (!ctx.ext || bel() == "0") {
            if let Some(slot) = standard_tabular_slot(kind, &rec.sig) {
                if at(rec, slot).and_then(|s| s.list()).is_some_and(|l| l.len() == 1 && tok(l.first()) == Some("0")) {
                    continue;
                }
            }
        }
        let Some(rule) = rule else { continue };
        let presence = rule.get("presence").filter(|x| x.is_object());
        let ppath = presence.and_then(|x| x.get("path")).map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string()));
        let by_record = presence.is_some() && ppath.as_deref().is_some_and(|x| x.starts_with('.'));
        let checks = !multi_type
            && !(kind == "Configuration" && !ctx.ext)
            && (ctx.ext || (p != "StandardAttributes" || by_record) && !(presence.is_some() && ppath.as_deref().is_some_and(|x| x.starts_with("@ps:"))));
        if checks && !super::rec::present(rule, rec) {
            continue;
        }
        let unless = rule.get("unless").filter(|u| u.is_object());
        let mut v = match unless {
            Some(u) if done.get(u["tag"].as_str().unwrap_or("")).and_then(|x| x.as_deref()) == u["value"].as_str() && u["value"].is_string() => u["then"].as_str().map(str::to_string),
            _ => property(p, rule, rec, ctx),
        };
        if p == "MainFilterOnPeriod" && !ctx.ext && done.get("WriteMode").and_then(|x| x.as_deref()) == Some("<WriteMode>RecorderSubordinate</WriteMode>") {
            v = Some("<MainFilterOnPeriod>false</MainFilterOnPeriod>".into());
        }
        if v.is_none() {
            if let Some(h) = header {
                v = match p {
                    "Name" => st(h.get(2)).map(|s| if s.is_empty() { "<Name/>".into() } else { format!("<Name>{}</Name>", text(s)) }),
                    "Synonym" => loc(p, h.get(3)),
                    "Comment" => st(h.get(4)).map(|s| if s.is_empty() { "<Comment/>".into() } else { format!("<Comment>{}</Comment>", text(s)) }),
                    _ => None,
                };
            }
        }
        if v.is_none() {
            v = from_other_shapes(ctx, kind, rec, p);
        }
        if v.is_none() {
            if let Some(d) = legacy_defaults.as_ref().and_then(|d| d.get(p)) {
                v = Some(d.clone());
            }
        }
        if p == "MainFilterOnPeriod" && done.get("InformationRegisterPeriodicity").and_then(|x| x.as_deref()) == Some("<InformationRegisterPeriodicity>Nonperiodical</InformationRegisterPeriodicity>") {
            v = Some("<MainFilterOnPeriod>false</MainFilterOnPeriod>".into());
        }
        if p == "ConfigurationExtensionCompatibilityMode" && !ctx.ext {
            if let Some(x) = &v {
                if crate::re!(r"Version\d+_\d+_\d+").is_match(x) {
                    v = Some(format!("<{p}>Version{}</{p}>", if ctx.profile == "854" { "8_5_4" } else if ctx.fmt == "85" { "8_5_1" } else { "8_3_27" }));
                }
            }
        }
        // the property came with 8.5.4: the export of 8.5.1 has no such element
        if p == "DynamicDataRestructuringUseMode" && (ctx.profile == "85" || ctx.profile == "854" && (ctx.ext || super::rec::sat(rec, rpath) == "1")) {
            continue;
        }
        let v = possible_value(p, v);
        done.insert(p.to_string(), v.clone());
        match v {
            None => {
                if presence.is_none() || ppath.as_deref().is_some_and(|x| !x.is_empty()) {
                    missing.push(p.to_string());
                }
            }
            Some(v) => out.push(v),
        }
    }
    if !missing.is_empty() {
        notes.push(format!("{where_}: не переведены свойства {}", missing.join(", ")));
    }
    let own_obj = !ctx.ext || bel() == "0";
    let nbk = rec.nb;
    if own_obj && st(nbk.get(2)) == Some(rec.name.as_str()) {
        let name_line = format!("<Name>{}</Name>", esc(&rec.name));
        if let Some(name_at) = out.iter().position(|l| *l == name_line) {
            if nbk.get(3).and_then(|x| x.list()).is_some() && !out.iter().any(|l| crate::re!(r"^<Synonym[ />]").is_match(l)) {
                if let Some(s) = loc("Synonym", nbk.get(3)) {
                    out.insert(name_at + 1, s);
                }
            }
        }
        if let Some(cm) = out.iter().position(|l| l == "<Comment/>") {
            let has_path = props.get("Comment").and_then(|c| c.get("path")).and_then(Value::as_str).is_some_and(|p| !p.is_empty());
            if let Some(c) = st(nbk.get(4)).filter(|c| !c.is_empty()) {
                if !has_path {
                    out[cm] = format!("<Comment>{}</Comment>", text(c));
                }
            }
        }
    }
    if ctx.ext && ctx.profile == "854" && kind == "Configuration" && !props.contains_key("DefaultExtensionPropertyCheckAction") {
        let np = out.iter().position(|l| crate::re!(r"^<NamePrefix[/>]").is_match(l));
        out.insert(np.unwrap_or(out.len()), LEGACY_EXTENSION_POLICY_XML.into());
    }
    if ctx.ext && ctx.profile == "854" && tok(nb.get(5)) == Some("1") {
        let action: Option<&str> = if tok(nb.first()) == Some("4") {
            extension_object_action_index(nb).and_then(|i| tok(nb.get(i))).and_then(|a| a.parse::<usize>().ok()).and_then(|a| EXTENSION_ACTIONS.get(a).copied())
        } else if matches!(tok(nb.first()), Some("0" | "1" | "2" | "3")) {
            Some("Auto")
        } else {
            None
        };
        let layout: Option<(&str, usize)> = match kind {
            "Form" | "CommonForm" => Some(("15", 6)),
            "Template" => Some(("3", 3)),
            "CommonTemplate" => Some(("5", 3)),
            _ => None,
        };
        let change_action = layout.map(|(v, n)| {
            let body: Option<&[B]> = match kind {
                "Form" | "CommonForm" => form_descriptor_body(rec),
                _ => super::rec::at_path(rec.root, ".1").map(|b| b.items()),
            };
            match body {
                Some(b) if tok(b.first()) == Some(v) && b.len() == n + 1 => tok(b.get(n)).and_then(|a| a.parse::<usize>().ok()).and_then(|a| EXTENSION_ACTIONS.get(a).copied()).unwrap_or("undefined"),
                _ => "Warning",
            }
        });
        if action.is_some() || change_action.is_some() {
            let anchors: &[&str] = if kind == "Configuration" { &["ConfigurationExtensionPurpose"] } else { &["ExtendedConfigurationObject", "Comment", "Name"] };
            let mut position = None;
            for a in anchors {
                position = out.iter().position(|l| l.starts_with(&format!("<{a}>")) || *l == format!("<{a}/>"));
                if position.is_some() {
                    break;
                }
            }
            let mut ins = position.map_or(out.len(), |p| p + 1);
            if let Some(a) = action {
                out.insert(ins, format!("<ActionOnConfigurationObjectMissing>{a}</ActionOnConfigurationObjectMissing>"));
                ins += 1;
            }
            if let Some(c) = change_action {
                if kind == "Template" || kind == "CommonTemplate" {
                    if let Some(t) = out.iter().position(|l| l.starts_with("<TemplateType>")) {
                        ins = t + 1;
                    }
                }
                out.insert(ins, format!("<ActionOnConfigurationExtensionChangeError>{c}</ActionOnConfigurationExtensionChangeError>"));
            }
        }
    }
    out.push("</Properties>".into());
    let frame = rules.get("childFrame").and_then(Value::as_str);
    if frame == Some("empty") && children.is_empty() {
        out.push("<ChildObjects/>".into());
    } else if frame != Some("none") || !children.is_empty() {
        if children.is_empty() {
            out.push("<ChildObjects/>".into());
        } else {
            out.push("<ChildObjects>".into());
            out.extend(children.iter().cloned());
            out.push("</ChildObjects>".into());
        }
    }
    out.push(format!("</{tag}>"));
    out.join(NL)
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
