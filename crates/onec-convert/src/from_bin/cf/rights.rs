//! A role's rights (v8-cf-export.js rightsXml and the rows the platform keeps without writing them).
use super::conv::{accounting_dimension_name, bag_code, esc, text};
use super::ctx::Ctx;
use super::rec::{is_digits, is_uuid, js_str, st, sv, tok, NIL};
use super::unpack::{document_of, ext_version};
use crate::from_bin::Val;
use crate::to_bin::brace::B;
use crate::to_bin::cf::data::r;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const STD_TS: &str = "28db313d-dbc2-4b83-8c4a-d2aeee708062";
const STD_FIELD: &str = "03f171e8-326f-41c6-9fa5-932a0b12cddf";
const ADMIN_854: &[(&str, &str)] = &[
    ("51ba8628-5990-4de9-8604-de8d39eb9ee3", "MainConfigurationChange"),
    ("dda4cf6e-2683-4236-aa92-4f5cbcca27a1", "MainConfigurationRead"),
    ("c5e68b78-9f70-4e1e-b125-2a438b18fa65", "ConfigurationExtensionsRead"),
    ("f2c94373-c301-4ac6-b5ac-15b3393f0e8a", "UsersRead"),
    ("978ef320-d570-419e-bb4b-216150a956b3", "Debug"),
];
fn derived_right(name: &str) -> Option<&'static str> {
    Some(match name {
        "InteractiveDeletePredefinedData" => "InteractiveDelete",
        "InteractiveSetDeletionMarkPredefinedData" => "InteractiveSetDeletionMark",
        "InteractiveClearDeletionMarkPredefinedData" => "InteractiveClearDeletionMark",
        "InteractiveDeleteMarkedPredefinedData" => "InteractiveDeleteMarked",
        "ViewDataHistory" | "EditDataHistoryVersionComment" | "SwitchToDataHistoryVersion" => "View",
        _ => return None,
    })
}
fn names_of(kind: &str) -> Option<&'static Map<String, Value>> {
    r(&["rights", "names", kind]).as_object()
}
fn order_of(kind: &str) -> Vec<String> {
    r(&["rights", "order", kind]).as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
/// uuid → right over the kinds; a uuid known under several names stays out.
static ANY_RIGHT: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let mut map: HashMap<String, String> = HashMap::new();
    let mut many: HashSet<String> = HashSet::new();
    if let Some(all) = r(&["rights", "names"]).as_object() {
        for m in all.values() {
            for (u, n) in m.as_object().into_iter().flatten() {
                let n = n.as_str().unwrap_or("").to_string();
                match map.get(u) {
                    Some(prev) if *prev != n => {
                        many.insert(u.clone());
                    }
                    Some(_) => {}
                    None => {
                        map.insert(u.clone(), n);
                    }
                }
            }
        }
    }
    for u in many {
        map.remove(&u);
    }
    map
});
fn kind_of_name(full: &str) -> String {
    full.split('.').enumerate().filter(|(i, _)| i % 2 == 0).map(|x| x.1).collect::<Vec<_>>().join(".")
}
fn std_tabular(kind: &str, code: &str) -> Option<&'static str> {
    Some(match (kind, code) {
        ("ChartOfAccounts", "-12") => "ExtDimensionTypes",
        ("ChartOfCalculationTypes", "-30") => "LeadingCalculationTypes",
        ("ChartOfCalculationTypes", "-20") => "DisplacingCalculationTypes",
        ("ChartOfCalculationTypes", "-10") => "BaseCalculationTypes",
        _ => return None,
    })
}
fn std_tabular_attr(kind: &str, code: &str) -> Option<&'static str> {
    super::conv::bag_code(&format!("{kind}/StandardTabularSection"), &format!("{{{code}}}")).and_then(|n| {
        ["TurnoversOnly", "Predefined", "ExtDimensionType", "LineNumber", "CalculationType"].into_iter().find(|x| *x == n)
    })
}
fn t(v: Option<&B>) -> &str {
    tok(v).unwrap_or("\u{0}")
}

const LINE_NUMBER_CODES: &[(&str, &str)] = &[
    ("Catalog", "-10"), ("Document", "-10"), ("ExchangePlan", "-10"), ("ChartOfCharacteristicTypes", "-10"),
    ("DataProcessor", "-3"), ("Report", "-3"), ("ChartOfCalculationTypes", "-100"),
];
fn hidden_line_number_right(entry: &[B], names: &HashMap<String, String>) -> bool {
    if entry.len() != 2 {
        return false;
    }
    let (Some(h), Some(b)) = (entry[0].list(), entry[1].list()) else { return false };
    let Some(field) = h.get(3).and_then(|f| f.list()) else { return false };
    if h.len() != 5 || t(h.first()) != "1" || !tok(h.get(1)).is_some_and(is_uuid) || t(h.get(2)) != "1" || field.len() != 2
        || !LINE_NUMBER_CODES.iter().any(|c| c.1 == t(field.first())) || t(field.get(1)) != STD_FIELD
        || !matches!(tok(h.get(4)), Some("0" | "1" | "2" | "3")) || t(b.first()) != "0" || (b.len() != 3 && b.len() != 5)
    {
        return false;
    }
    let owner = names.get(t(h.get(1))).map(String::as_str).unwrap_or("");
    let Some(section) = crate::re!(r"^([^.]+)\.[^.]+\.TabularSection\.[^.]+$").captures(owner) else { return false };
    if LINE_NUMBER_CODES.iter().find(|c| c.0 == &section[1]).map(|c| c.1) != Some(t(field.first())) {
        return false;
    }
    let rights = names_of("Catalog.TabularSection.Attribute");
    let mut seen = HashSet::new();
    let mut i = 1;
    while i < b.len() {
        let id = t(b.get(i));
        let n = rights.and_then(|m| m.get(id)).and_then(Value::as_str).unwrap_or("");
        if !(n == "View" || n == "Edit") || !seen.insert(id.to_string()) || !matches!(tok(b.get(i + 1)), Some("1" | "-1")) {
            return false;
        }
        i += 2;
    }
    true
}
fn hidden_role_right(entry: &[B], names: &HashMap<String, String>, default_attributes: bool) -> bool {
    if hidden_line_number_right(entry, names) {
        return true;
    }
    if !default_attributes || entry.len() != 2 {
        return false;
    }
    let (Some(h), Some(b)) = (entry[0].list(), entry[1].list()) else { return false };
    let Some(field) = h.get(3).and_then(|f| f.list()) else { return false };
    if h.len() != 5 || t(h.first()) != "1" || !tok(h.get(1)).is_some_and(is_uuid) || t(h.get(2)) != "1" || t(h.get(4)) != "1"
        || field.len() != 2 || tok(field.first()).is_none() || t(field.get(1)) != STD_FIELD || b.len() != 5 || t(b.first()) != "0"
        || t(b.get(1)) != "1c87578f-9e09-4ec0-a991-5629c87b1588" || t(b.get(2)) != "1"
        || t(b.get(3)) != "33200740-82b0-4de7-8556-d3fb25ca4328" || t(b.get(4)) != "-1"
    {
        return false;
    }
    let owner = names.get(t(h.get(1))).map(String::as_str).unwrap_or("");
    let f0 = t(field.first());
    crate::re!(r"^InformationRegister\.[^.]+$").is_match(owner) && crate::re!(r"^-[2-5]$").is_match(f0)
        || crate::re!(r"^Catalog\.[^.]+$").is_match(owner) && crate::re!(r"^(?:-[2-8]|-10|-13)$").is_match(f0)
}
fn configuration_role_default_right(name: &str, id: &str, profile: &str) -> bool {
    crate::re!(r"^(MainWindowMode\w+|AnalyticsSystemClient)$").is_match(name) || profile == "854" && ADMIN_854.iter().any(|a| a.0 == id)
}
fn stale_configuration_role_right(entry: &[B], names: &HashMap<String, String>) -> bool {
    if entry.len() != 2 {
        return false;
    }
    let (Some(h), Some(b)) = (entry[0].list(), entry[1].list()) else { return false };
    if h.len() != 4 || t(h.first()) != "1" || t(h.get(2)) != "0" || t(h.get(3)) != "0" || !tok(h.get(1)).is_some_and(is_uuid) || t(h.get(1)) == NIL
        || !crate::re!(r"^Configuration\.[^.]+$").is_match(names.get(t(h.get(1))).map(String::as_str).unwrap_or(""))
        || t(b.first()) != "0" || b.len() % 2 != 1
    {
        return false;
    }
    let conf = names_of("Configuration");
    let cat = names_of("Catalog");
    let mut stale = false;
    let mut i = 1;
    while i < b.len() {
        let Some(code) = tok(b.get(i)) else { return false };
        if !matches!(tok(b.get(i + 1)), Some("1" | "-1")) {
            return false;
        }
        if conf.is_some_and(|m| m.contains_key(code)) || ADMIN_854.iter().any(|a| a.0 == code) {
            i += 2;
            continue;
        }
        if !cat.is_some_and(|m| m.contains_key(code)) && code != "c6de80da-a4f7-4ce9-bbeb-0b00ea564ec1" {
            return false;
        }
        stale = true;
        i += 2;
    }
    stale
}

struct Right {
    name: String,
    value: bool,
}
struct Cond {
    fields: Vec<String>,
    text: String,
}
struct ObjRights {
    key: String,
    full: String,
    rights: Vec<Right>,
    conds: HashMap<String, Vec<Cond>>,
}

pub fn rights_xml(ctx: &Ctx, tree: &B, notes: &mut Vec<String>, where_: &str, own_role: bool) -> Option<String> {
    let tl = tree.list();
    let Some(entries) = tl.and_then(|l| l.get(1)).and_then(|x| x.list()) else {
        notes.push(format!("{where_}: права не распознаны"));
        return None;
    };
    let tl = tl.unwrap();
    let f_new = t(tl.get(3)) == "1";
    let f_attr = matches!(t(tl.get(4)), "0" | "1");
    let f_ind = t(tl.get(5)) == "1";
    let compat = ctx.compat.unwrap_or(0);
    let legacy_history = !ctx.ext && compat > 0 && compat <= 80308 && t(tl.first()) == "10";
    let legacy_fields = ctx.html82 || compat > 0 && compat < 80300;
    let mut objs: Vec<ObjRights> = Vec::new();
    for it in entries.iter().skip(1) {
        let Some(itl) = it.list() else { continue };
        let (Some(h), Some(_)) = (itl.first().and_then(|x| x.list()), itl.get(1).and_then(|x| x.list())) else { continue };
        if !ctx.ext && hidden_role_right(itl, &ctx.names, f_attr) {
            continue;
        }
        let mut full: Option<String> = None;
        let mut key = String::new();
        let mut ref_s: Option<String> = tok(h.get(1)).map(str::to_string);
        let mut ref_code: Option<(String, String)> = None;
        let h3 = h.get(3).and_then(|x| x.list());
        if let (Some(r0), Some(h3)) = (&ref_s, h3) {
            if t(h3.get(1)) == STD_TS {
                if let Some(owner) = ctx.names.get(r0) {
                    let k = kind_of_name(owner);
                    let tsn = std_tabular(&k, t(h3.first()));
                    let tsa = if t(h.get(2)) == "2" { h.get(4).and_then(|x| x.list()).and_then(|h4| std_tabular_attr(&k, t(h4.first()))) } else { None };
                    if let Some(tsn) = tsn {
                        if t(h.get(2)) == "1" || tsa.is_some() {
                            full = Some(format!("{owner}.StandardTabularSection.{tsn}{}", tsa.map(|a| format!(".StandardAttribute.{a}")).unwrap_or_default()));
                            let n0: i64 = t(h3.first()).parse().unwrap_or(0);
                            let n1 = h.get(4).and_then(|x| x.list()).and_then(|h4| tok(h4.first())).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
                            key = format!("{r0}:{}{}", 1000 + n0, if tsa.is_some() { format!(":{}", 1000 + n1) } else { String::new() });
                            ref_s = None;
                        }
                    }
                }
            }
        }
        if let (Some(r0), Some(h3), Some(h4)) = (&ref_s, h3, h.get(4).and_then(|x| x.list())) {
            if t(h.get(2)) == "2" && t(h3.first()) == t(h4.first()) && t(h3.get(1)) == STD_FIELD && crate::re!(r"^AccountingRegister\.[^.]+$").is_match(ctx.names.get(r0).map(String::as_str).unwrap_or("")) {
                if let Some(dim) = accounting_dimension_name(&B::L(h4[..2.min(h4.len())].to_vec())) {
                    full = Some(format!("{}.StandardAttribute.{dim}", ctx.names[r0]));
                    key = format!("{r0}:999:{:0>16}{}", js_str(&h4[0]), if dim.starts_with("ExtDimensionType") { "1" } else { "0" });
                    ref_s = None;
                }
            }
        }
        if let (Some(r0), Some(h3)) = (&ref_s, h3) {
            if tok(h3.first()).is_some_and(|c| crate::re!(r"^-\d+$").is_match(c)) {
                ref_code = Some((t(h3.first()).to_string(), r0.clone()));
                ref_s = None;
            }
        }
        if full.is_none() {
            if let Some(r0) = &ref_s {
                full = ctx.names.get(r0).cloned();
                key = r0.clone();
            } else if let Some((code, owner)) = &ref_code {
                if let Some(of) = ctx.names.get(owner) {
                    if let Some(n) = bag_code(&kind_of_name(of).replace('.', "/"), &format!("{{{code}}}")) {
                        full = Some(format!("{of}.StandardAttribute.{n}"));
                        key = format!("{owner}:{}", 1000 + code.parse::<i64>().unwrap_or(0));
                    }
                }
            }
        }
        let Some(full) = full else {
            notes.push(format!("{where_}: объект прав не найден {}", sv(&itl[0])));
            continue;
        };
        let mut kind = kind_of_name(&full);
        let stale_configuration = kind == "Configuration" && !ctx.ext && stale_configuration_role_right(itl, &ctx.names);
        if names_of(&kind).is_none() && crate::re!(r"^Subsystem(\.Subsystem){2,}$").is_match(&kind) {
            kind = "Subsystem.Subsystem".into();
        }
        let mut names: Vec<(String, String)> = names_of(&kind).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
        let mut order = order_of(&kind);
        let configuration854 = kind == "Configuration" && ctx.profile == "854";
        if configuration854 {
            for (u, n) in ADMIN_854 {
                if let Some(e) = names.iter_mut().find(|x| x.0 == *u) {
                    e.1 = n.to_string();
                } else {
                    names.push((u.to_string(), n.to_string()));
                }
            }
            if let Some(p) = order.iter().position(|x| x == "ExclusiveModeTerminationAtSessionStart") {
                for (i, (_, n)) in ADMIN_854.iter().enumerate() {
                    order.insert(p + 1 + i, n.to_string());
                }
            } else {
                order.splice(0..0, ADMIN_854.iter().map(|a| a.1.to_string()));
            }
        }
        if kind == "Interface" && names_of(&kind).is_none() {
            names = vec![("c6de80da-a4f7-4ce9-bbeb-0b00ea564ec1".into(), "Use".into())];
            order = vec!["Use".into()];
        }
        if crate::re!(r"\.(?:TabularSection(\.Attribute)?|StandardTabularSection(\.StandardAttribute)?)$").is_match(&kind) && names_of(&kind).is_none() {
            let tk = if kind.ends_with("Attribute") { "Catalog.TabularSection.Attribute" } else { "Catalog.TabularSection" };
            names = names_of(tk).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            order = order_of(tk);
        }
        if kind.ends_with(".StandardAttribute") && names_of(&kind).is_none() {
            let ak = format!("{}Attribute", &kind[..kind.len() - "StandardAttribute".len()]);
            let src = if names_of(&ak).is_some() { ak.clone() } else { "Catalog.Attribute".into() };
            names = names_of(&src).map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            order = if r(&["rights", "order", &ak]).is_array() { order_of(&ak) } else { order_of("Catalog.Attribute") };
        }
        let name_of = |u: &str| names.iter().find(|x| x.0 == u).map(|x| x.1.clone());
        if kind == "Configuration" && !ctx.root_id.is_empty() {
            key = ctx.root_id.clone();
        }
        let mut mask: i64 = h.last().and_then(|x| tok(Some(x))).and_then(|x| x.parse::<f64>().ok()).map(|x| x as i64).unwrap_or(0);
        let def = if crate::re!(r"\.(Attribute|TabularSection|Dimension|Resource|StandardAttribute|StandardTabularSection|AccountingFlag|ExtDimensionAccountingFlag|AddressingAttribute)$").is_match(&kind) { f_attr } else { f_new };
        if configuration854 && own_role {
            mask |= 2;
        }
        let mut b: Vec<B> = itl[1].items().to_vec();
        let mut k = 1;
        if t(b.first()) == "1" && tok(b.get(1)).is_some_and(is_digits) {
            k = 2;
        }
        let is_id = |x: Option<&B>| tok(x).is_some_and(is_uuid);
        let mut k_end = k;
        while k_end + 1 < b.len() && is_id(b.get(k_end)) {
            k_end += 2;
        }
        let mut given: Vec<(String, String)> = Vec::new();
        let mut q = k;
        while q < k_end {
            let id = js_str(&b[q]);
            let n = name_of(&id).filter(|n| !n.is_empty()).unwrap_or(id);
            let v = b.get(q + 1).map(js_str).unwrap_or_default();
            if let Some(e) = given.iter_mut().find(|e| e.0 == n) {
                e.1 = v;
            } else {
                given.push((n, v));
            }
            q += 2;
        }
        let gv = |n: &str| given.iter().find(|e| e.0 == n).map(|e| e.1.clone());
        let adopted_configuration_rights = kind == "Configuration" && ctx.ext && !own_role && mask == 3 && order.iter().all(|n| gv(n).is_some());
        let mut extra: Vec<B> = Vec::new();
        for (u, n) in &names {
            if gv(n).is_some() {
                continue;
            }
            let base = derived_right(n);
            if legacy_history && gv("Read").as_deref() == Some("-1") && gv("Update").as_deref() == Some("-1") && crate::re!(r"^(ReadDataHistory(?:OfMissingData)?|UpdateDataHistory(?:OfMissingData|VersionComment)?)$").is_match(n) {
                extra.push(B::T(u.clone()));
                extra.push(B::T("-1".into()));
            } else if let Some(bv) = base.and_then(|b| gv(b)) {
                extra.push(B::T(u.clone()));
                extra.push(B::T(if bv == "1" && f_new { "1" } else { "-1" }.into()));
            }
        }
        if !extra.is_empty() {
            let n = extra.len();
            let tail = b.split_off(k_end.min(b.len()));
            b.extend(extra);
            b.extend(tail);
            k_end += n;
        }
        let mut restricted: HashSet<String> = HashSet::new();
        if tok(b.get(k_end)).is_some_and(is_digits) {
            let n: usize = t(b.get(k_end)).parse().unwrap_or(0);
            for q2 in 0..n {
                if let Some(r2) = b.get(k_end + 1 + q2).and_then(|x| x.list()) {
                    if !r2.get(1).and_then(|x| x.list()).is_some_and(|x| t(x.first()) == "0") {
                        restricted.insert(r2.first().map(js_str).unwrap_or_default());
                    }
                }
            }
        }
        let mut any_true = false;
        let mut q0 = k;
        while q0 + 1 < b.len() && is_id(b.get(q0)) {
            if t(b.get(q0 + 1)) == "1" {
                any_true = true;
            }
            q0 += 2;
        }
        let mut rights: Vec<Right> = Vec::new();
        while k + 1 < b.len() && is_id(b.get(k)) {
            let id = js_str(&b[k]);
            let v = t(b.get(k + 1)).to_string();
            k += 2;
            if v != "1" && v != "-1" {
                continue;
            }
            let res = restricted.contains(&id);
            if !res && mask & 2 == 0 && (v == "1") == def {
                continue;
            }
            let preserve_denial = false;
            let _ = configuration_role_default_right;
            if !res && mask & 2 != 0 && v == "-1" && !adopted_configuration_rights && !preserve_denial && (kind == "Configuration" || def || own_role) {
                continue;
            }
            let mut rn = name_of(&id).filter(|n| !n.is_empty());
            if rn.is_none() {
                if let Some(o) = ANY_RIGHT.get(&id) {
                    if order.contains(o) {
                        rn = Some(o.clone());
                    }
                }
            }
            let Some(rn) = rn else {
                if !stale_configuration {
                    notes.push(format!("{where_}: неизвестное право {id} у {kind}"));
                }
                continue;
            };
            rights.push(Right { name: rn, value: v == "1" });
        }
        let mut conds: HashMap<String, Vec<Cond>> = HashMap::new();
        if tok(b.get(k)).is_some_and(is_digits) {
            let n: usize = t(b.get(k)).parse().unwrap_or(0);
            for q in 0..n {
                let Some(rr) = b.get(k + 1 + q).and_then(|x| x.list()) else { continue };
                let id = rr.first().map(js_str).unwrap_or_default();
                let cn = name_of(&id).filter(|n| !n.is_empty()).or_else(|| ANY_RIGHT.get(&id).filter(|o| order.contains(o)).cloned());
                let (Some(cn), Some(lst)) = (cn, rr.get(1).and_then(|x| x.list())) else { continue };
                let mut cl: Vec<Cond> = Vec::new();
                let m: usize = t(lst.first()).parse().unwrap_or(0);
                for q3 in 1..=m {
                    let Some(c1) = lst.get(q3).and_then(|x| x.list()) else { continue };
                    let Some(text_s) = st(c1.get(1)) else { continue };
                    let mut fl: Vec<String> = Vec::new();
                    for f0 in c1.iter().skip(3) {
                        let Some(cell) = f0.list().and_then(|f| f.last()).and_then(|c| c.list()) else { continue };
                        if cell.len() > 1 {
                            if let Some(n) = ctx.names.get(&js_str(&cell[1])) {
                                fl.push(n.rsplit('.').next().unwrap_or("").to_string());
                                continue;
                            }
                        }
                        if cell.len() == 1 {
                            let c0 = js_str(&cell[0]);
                            let mut sf = bag_code(&kind, &format!("{{{c0}}}")).or_else(|| match c0.as_str() {
                                "-2" => Some("LineNumber".into()),
                                "-5" | "-8" => Some("Ref".into()),
                                _ => None,
                            });
                            let dv = match kind.as_str() {
                                "Document" => Some("-6"),
                                "Catalog" => Some("-9"),
                                _ => None,
                            };
                            if sf.is_none() && (ctx.html82 || legacy_fields && dv == Some(c0.as_str())) {
                                sf = Some("DataVersion".into());
                            }
                            if let Some(sf) = sf {
                                fl.push(sf);
                            }
                        }
                    }
                    if legacy_fields {
                        fl.sort();
                    }
                    cl.push(Cond { fields: fl, text: text_s.to_string() });
                }
                if cl.len() > 1 {
                    cl.retain(|c| !c.text.is_empty() || !c.fields.is_empty());
                }
                if !cl.is_empty() {
                    conds.insert(cn, cl);
                }
            }
        }
        if kind == "Configuration" && (!rights.is_empty() || !ctx.ext && any_true) && !((ctx.html82 || legacy_history) && f_new) {
            let seen: HashSet<String> = b.iter().skip(1).filter_map(|x| tok(Some(x)).map(str::to_string)).collect();
            for (u, n) in &names {
                if !seen.contains(u) && crate::re!(r"^(MainWindowMode\w+|AnalyticsSystemClient)$").is_match(n) {
                    rights.push(Right { name: n.clone(), value: true });
                }
            }
        }
        if kind == "Configuration" && compat > 0 && compat < 80300 && !ctx.ext && t(tl.first()) == "6" && !rights.is_empty() {
            if let Some(adm) = gv("Administration") {
                let mut defaults = vec!["TechnicalSpecialistMode", "SaveUserData"];
                if adm == "1" {
                    defaults.extend(["DataAdministration", "ExclusiveModeTerminationAtSessionStart"]);
                }
                for n in defaults {
                    if gv(n).is_none() {
                        rights.push(Right { name: n.into(), value: true });
                    }
                }
            }
        }
        if configuration854 && (!ctx.ext || own_role) {
            if let Some(v) = rights.iter().find(|r| r.name == "Administration").map(|r| r.value) {
                for (_, n) in ADMIN_854 {
                    if gv(n).is_none() {
                        rights.push(Right { name: n.to_string(), value: v });
                    }
                }
            }
        }
        let pos = |n: &str| order.iter().position(|x| x == n).map_or(-1, |p| p as i64);
        rights.sort_by_key(|r| pos(&r.name));
        if rights.is_empty() {
            continue;
        }
        objs.push(ObjRights { key, full, rights, conds });
    }
    objs.sort_by(|a, b| a.key.encode_utf16().cmp(b.key.encode_utf16()));
    let mut out = vec![
        format!("<Rights xmlns=\"http://v8.1c.ru/8.2/roles\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:type=\"Rights\" version=\"{}\">", ext_version(ctx)),
        format!("\t<setForNewObjects>{f_new}</setForNewObjects>"),
        format!("\t<setForAttributesByDefault>{f_attr}</setForAttributesByDefault>"),
        format!("\t<independentRightsOfChildObjects>{f_ind}</independentRightsOfChildObjects>"),
    ];
    for o in &objs {
        out.push("\t<object>".into());
        out.push(format!("\t\t<name>{}</name>", esc(&o.full)));
        for rt in &o.rights {
            out.push("\t\t<right>".into());
            out.push(format!("\t\t\t<name>{}</name>", rt.name));
            out.push(format!("\t\t\t<value>{}</value>", rt.value));
            for c in o.conds.get(&rt.name).into_iter().flatten() {
                out.push("\t\t\t<restrictionByCondition>".into());
                for f in &c.fields {
                    out.push(format!("\t\t\t\t<field>{}</field>", esc(f)));
                }
                out.push(if c.text.is_empty() { "\t\t\t\t<condition/>".into() } else { format!("\t\t\t\t<condition>{}</condition>", text(&c.text)) });
                out.push("\t\t\t</restrictionByCondition>".into());
            }
            out.push("\t\t</right>".into());
        }
        out.push("\t</object>".into());
    }
    if let Some(tp) = tl.get(2).and_then(|x| x.list()) {
        if tok(tp.first()).is_some_and(is_digits) {
            let n: usize = t(tp.first()).parse().unwrap_or(0);
            for i in 1..=n {
                match tp.get(i).and_then(|x| x.list()).and_then(|x| Some((st(x.first())?, st(x.get(1))?))) {
                    Some((name, cond)) => {
                        out.push("\t<restrictionTemplate>".into());
                        out.push(format!("\t\t<name>{}</name>", esc(name)));
                        out.push(if cond.is_empty() { "\t\t<condition/>".into() } else { format!("\t\t<condition>{}</condition>", text(cond)) });
                        out.push("\t</restrictionTemplate>".into());
                    }
                    None => notes.push(format!("{where_}: шаблон ограничения не распознан")),
                }
            }
        }
    }
    out.push("</Rights>".into());
    Some(document_of(&out))
}
